//! Tests against data loss.

mod common;

use std::fs;
use std::path::Path;

use common::*;
use exr::prelude::*;

const LEFTOVER: &str = "c.0001.exr-compressor.tmp";

fn count_temp_files(folder: &Path) -> usize {
    fs::read_dir(folder)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")
        })
        .count()
}

// ---------------------------------------------------------------- output against source

#[cfg(unix)]
#[test]
fn refuses_a_symlink_to_the_source() {
    let base = Folder::new("symlink");
    let (source, before) = source_with_two_frames(&base);
    let link = base.join("link");
    std::os::unix::fs::symlink(&source, &link).unwrap();
    let (code, text) = run(&[&source, &"-o", &link]);
    assert_unchanged(&before);
    assert_eq!(code, 2, "{text}");
    // Also for a folder behind the link that does not exist yet.
    let (code, text) = run(&[&source, &"-o", &link.join("new")]);
    assert_eq!(code, 2, "{text}");
    assert!(!source.join("new").exists());
}

#[cfg(unix)]
#[test]
fn refuses_a_dangling_symlink() {
    let base = Folder::new("dangling");
    let (source, before) = source_with_two_frames(&base);
    let link = base.join("link");
    std::os::unix::fs::symlink(base.join("nowhere"), &link).unwrap();
    let (code, text) = run(&[&source, &"-o", &link]);
    assert_unchanged(&before);
    assert_eq!(code, 2, "{text}");
}

#[test]
fn refuses_other_spellings_of_the_source() {
    let base = Folder::new("spelling");
    let (source, before) = source_with_two_frames(&base);
    let mut outputs = vec![source.join("..").join("source"), source.join(".")];
    // Only on file systems that ignore case.
    if base.join("SOURCE").exists() {
        outputs.push(base.join("SOURCE"));
    }
    for output in outputs {
        let (code, text) = run(&[&source, &"-o", &output]);
        assert_unchanged(&before);
        assert_eq!(code, 2, "{}: {text}", output.display());
    }
}

#[test]
fn refuses_a_relative_path_to_the_source() {
    let base = Folder::new("relative");
    let (source, before) = source_with_two_frames(&base);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_organics-exr-compressor"))
        .current_dir(&*base)
        .arg(&source)
        .args(["-o", "./source"])
        .output()
        .unwrap();
    assert_unchanged(&before);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn refuses_an_output_inside_the_source() {
    let base = Folder::new("inside");
    let (source, before) = source_with_two_frames(&base);
    let output = source.join("not").join("there").join("yet");
    let (code, text) = run(&[&source, &"-o", &output]);
    assert_eq!(code, 2, "{text}");
    assert!(!source.join("not").exists(), "folder was created anyway");

    // Without subfolders nothing can mix.
    let (code, text) = run(&[&source, &"-o", &output, &"--no-recurse"]);
    assert_eq!(code, 0, "{text}");
    assert_unchanged(&before);
}

#[test]
fn refuses_a_source_inside_the_output() {
    let base = Folder::new("outside");
    let (source, before) = source_with_two_frames(&base);
    let (code, text) = run(&[&source, &"-o", &&*base]);
    assert_unchanged(&before);
    assert_eq!(code, 2, "{text}");
}

#[test]
fn does_not_write_to_a_hardlink_of_the_source() {
    let base = Folder::new("hardlink");
    let (source, before) = source_with_two_frames(&base);
    let output = base.join("output");
    fs::create_dir_all(&output).unwrap();
    fs::hard_link(source.join("b.0001.exr"), output.join("b.0001.exr")).unwrap();
    let (code, text) = run(&[&source, &"-o", &output]);
    assert_unchanged(&before);
    // Linux may not see on an SMB share that both names are one file. Then the output
    // gets a file of its own, which leaves the source alone as well.
    if std::env::var_os("TEST_ON_SMB").is_none() {
        assert_eq!(code, 1, "{text}");
    }
}

#[cfg(unix)]
#[test]
fn a_symlink_deep_in_the_output_does_not_lead_into_the_source() {
    let base = Folder::new("deep_link");
    let source = base.join("source");
    let (one, two) = (source.join("one/x.exr"), source.join("two/x.exr"));
    write_simple(&one, Compression::Uncompressed);
    write_simple(&two, Compression::ZIP16);
    let before = [Snapshot::of(&one), Snapshot::of(&two)];
    let output = base.join("output");
    fs::create_dir_all(&output).unwrap();
    // output/one leads to source/two, so one/x.exr would overwrite two/x.exr.
    std::os::unix::fs::symlink(source.join("two"), output.join("one")).unwrap();
    let (code, text) = run(&[&source, &"-o", &output]);
    assert_unchanged(&before);
    assert_eq!(code, 1, "{text}");
}

#[test]
fn a_single_file_goes_into_the_output_folder() {
    let base = Folder::new("single");
    let (source, before) = source_with_two_frames(&base);
    let file = source.join("a.0001.exr");
    let output = base.join("output");
    let (code, text) = run(&[&file, &"-o", &output]);
    assert_eq!(code, 0, "{text}");
    assert!(output.join("a.0001.exr").is_file(), "{text}");

    // Its own folder would be the file itself.
    let (code, text) = run(&[&file, &"-o", &source]);
    assert_eq!(code, 2, "{text}");
    assert_unchanged(&before);
}

// ---------------------------------------------------------------- options

#[test]
fn refuses_to_replace_without_the_check() {
    let base = Folder::new("no_verify");
    let (source, before) = source_with_two_frames(&base);
    let (code, text) = run(&[&source, &"--in-place", &"--no-verify"]);
    assert_unchanged(&before);
    assert_eq!(code, 2, "{text}");
}

#[test]
fn refuses_lossy_methods() {
    let base = Folder::new("lossy");
    let (source, before) = source_with_two_frames(&base);
    for method in ["pxr24", "b44", "b44a", "dwaa", "dwab"] {
        let output = base.join(method);
        let (code, text) = run(&[&source, &"-o", &output, &"-z", &method]);
        assert_eq!(code, 2, "{method}: {text}");
        assert!(!output.exists());
    }
    assert_unchanged(&before);
}

#[test]
fn refuses_unclear_targets() {
    let base = Folder::new("targets");
    let (source, before) = source_with_two_frames(&base);
    assert_eq!(run(&[&source]).0, 2);
    assert_eq!(run(&[&source, &"--in-place", &"-o", &base.join("x")]).0, 2);
    // A file is no folder.
    assert_eq!(run(&[&source, &"-o", &source.join("a.0001.exr")]).0, 2);
    assert_unchanged(&before);
}

// ---------------------------------------------------------------- temporary files

#[test]
fn leaves_temporary_files_of_others_alone() {
    let base = Folder::new("foreign_temp");
    let (source, before) = source_with_two_frames(&base);
    let output = base.join("output");
    fs::create_dir_all(&output).unwrap();
    let foreign = output.join(LEFTOVER);
    fs::write(&foreign, b"belongs to another run").unwrap();
    let (code, text) = run(&[&source, &"-o", &output]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(fs::read(&foreign).unwrap(), b"belongs to another run");
    assert_eq!(count_temp_files(&output), 1, "own temporary files left");
    assert_unchanged(&before);
}

#[test]
fn does_not_copy_leftovers() {
    let base = Folder::new("leftovers");
    let (source, _) = source_with_two_frames(&base);
    fs::write(source.join(LEFTOVER), b"half a file").unwrap();
    let output = base.join("output");
    let (code, text) = run(&[&source, &"-o", &output]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(count_temp_files(&output), 0, "leftover was copied");
    assert!(text.contains(LEFTOVER), "not reported: {text}");
}

// ---------------------------------------------------------------- completeness

#[test]
fn the_output_folder_is_complete() {
    let base = Folder::new("complete");
    let (source, _) = source_with_two_frames(&base);
    write_simple(&source.join("sub/c_0001.exr"), Compression::PIZ);
    fs::write(source.join("slate.png"), b"not a real image").unwrap();
    fs::write(source.join("broken.0001.exr"), b"not an exr").unwrap();
    let output = base.join("output");
    let (code, text) = run(&[&source, &"-o", &output]);
    assert_eq!(code, 0, "{text}");
    for name in ["a.0001.exr", "b.0001.exr", "sub/c_0001.exr"] {
        assert!(output.join(name).is_file(), "{name} missing");
    }
    // Already compressed, another format, broken: all copied as they are.
    for name in ["b.0001.exr", "slate.png", "broken.0001.exr"] {
        Snapshot::of(&source.join(name)).assert_same_as(&output.join(name));
    }

    let output = base.join("no_extras");
    run(&[&source, &"-o", &output, &"--no-extras", &"--no-recurse"]);
    assert!(output.join("broken.0001.exr").is_file());
    assert!(!output.join("slate.png").exists() && !output.join("sub").exists());
}

#[cfg(unix)]
#[test]
fn reports_an_unreadable_subfolder() {
    use std::os::unix::fs::PermissionsExt;
    let base = Folder::new("locked");
    let (source, _) = source_with_two_frames(&base);
    let locked = source.join("locked");
    fs::create_dir_all(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    // Permissions do not stop root. Then there is nothing to test here.
    let effective = fs::read_dir(&locked).is_err();
    let (code, text) = run(&[&source, &"-o", &base.join("output")]);
    let (inspect_code, _) = run(&[&source, &"--inspect"]);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    if effective {
        assert_eq!((code, inspect_code), (1, 1), "{text}");
        assert!(text.contains("INCOMPLETE"), "{text}");
    }
}

#[cfg(unix)]
#[test]
fn an_unreadable_file_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let base = Folder::new("locked_file");
    let (source, _) = source_with_two_frames(&base);
    let file = source.join("a.0001.exr");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&file).is_err() {
        let (code, text) = run(&[&source, &"--in-place"]);
        assert_eq!(code, 1, "{text}");
    }
}

#[cfg(unix)]
#[test]
fn reports_skipped_symlinks() {
    let base = Folder::new("skipped");
    let (source, _) = source_with_two_frames(&base);
    std::os::unix::fs::symlink(source.join("a.0001.exr"), source.join("a.0002.exr")).unwrap();
    let (code, text) = run(&[&source, &"-o", &base.join("output")]);
    // A script must not take an output with gaps for a complete one.
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("a.0002.exr"), "{text}");
    assert!(text.contains("INCOMPLETE"), "{text}");
}

#[test]
fn a_copied_file_is_not_called_skipped() {
    let base = Folder::new("copied");
    let (source, _) = source_with_two_frames(&base);
    fs::write(source.join("note.txt"), b"note").unwrap();
    let (code, text) = run(&[&source, &"-o", &base.join("output")]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("COPY   note.txt"), "{text}");
    assert!(text.contains("COPY   b.0001.exr"), "{text}");
    assert!(!text.contains("SKIP"), "{text}");
}

#[test]
fn a_missing_source_is_refused_in_every_mode() {
    let base = Folder::new("missing");
    let source = base.join("nope");
    let output = base.join("output");
    let modes: [&[&dyn AsRef<std::ffi::OsStr>]; 3] = [
        &[&source, &"-o", &output],
        &[&source, &"--in-place"],
        &[&source, &"--inspect"],
    ];
    for mode in modes {
        let (code, text) = run(mode);
        assert_eq!(code, 2, "{text}");
        assert!(text.contains("cannot read the source"), "{text}");
    }
}

#[test]
fn a_broken_first_frame_does_not_hide_the_others() {
    let base = Folder::new("broken_first");
    let source = base.join("source");
    let good = source.join("a.0002.exr");
    let bad = source.join("a.0001.exr");
    write_simple(&good, Compression::Uncompressed);
    fs::write(&bad, b"not an exr").unwrap();
    let size = fs::metadata(&good).unwrap().len();
    let (_, text) = run(&[&source, &"--in-place"]);
    assert!(
        text.contains("a.0001.exr"),
        "broken frame not reported: {text}"
    );
    assert!(fs::metadata(&good).unwrap().len() < size);
    assert_eq!(fs::read(&bad).unwrap(), b"not an exr");
}

#[test]
fn counts_overwritten_files() {
    let base = Folder::new("overwrite");
    let (source, _) = source_with_two_frames(&base);
    let output = base.join("output");
    let (_, first) = run(&[&source, &"-o", &output]);
    assert!(!first.contains("overwrote"), "{first}");
    let (code, second) = run(&[&source, &"-o", &output]);
    assert_eq!(code, 0, "{second}");
    assert!(second.contains("overwrote 2 existing files"), "{second}");
}

// ---------------------------------------------------------------- replacing

#[test]
fn replacing_keeps_permissions_and_modification_time() {
    let base = Folder::new("metadata");
    let (source, _) = source_with_two_frames(&base);
    let file = source.join("a.0001.exr");
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    let handle = fs::File::options().write(true).open(&file).unwrap();
    handle.set_modified(time).unwrap();
    drop(handle);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
    }
    let size = fs::metadata(&file).unwrap().len();

    let (code, text) = run(&[&source, &"--in-place"]);
    assert_eq!(code, 0, "{text}");
    let after = fs::metadata(&file).unwrap();
    assert!(after.len() < size, "not compressed");
    assert_eq!(after.modified().unwrap(), time);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Some network drives do not store permissions. A renamed file shows it.
        let (probe, renamed) = (base.join("probe"), base.join("renamed"));
        fs::write(&probe, b"x").unwrap();
        fs::set_permissions(&probe, fs::Permissions::from_mode(0o640)).unwrap();
        fs::rename(&probe, &renamed).unwrap();
        let possible = fs::metadata(&renamed).unwrap().permissions().mode() & 0o777;
        assert_eq!(after.permissions().mode() & 0o777, possible);
    }
    assert_eq!(count_temp_files(&source), 0);
}
