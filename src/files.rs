//! Safe file handling: output checks, temporary files, copying, replacing.
//!
//! Everything that keeps a source file from getting lost lives here. This module knows
//! nothing about EXR.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use same_file::Handle;

use crate::language::t;

/// Ending of temporary files. Leftovers of an interrupted run are recognised by it.
pub const TEMP_SUFFIX: &str = ".exr-compressor.tmp";

pub fn is_leftover(path: &Path) -> bool {
    path.file_name().is_some_and(|n| {
        n.to_string_lossy()
            .to_ascii_lowercase()
            .ends_with(TEMP_SUFFIX)
    })
}

// ---------------------------------------------------------------- output checks

/// Resolves a path whose last folders may not exist yet.
///
/// The existing part is made canonical, the rest is appended. A dangling symlink or a
/// file in the middle of the path is an error: no folder could be created there.
fn resolve(path: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let mut resolved = PathBuf::new();
    let mut rest = absolute.components().peekable();
    while let Some(component) = rest.peek() {
        let next = resolved.join(component);
        // A bare prefix or root such as `C:\` cannot always be queried on Windows.
        let named = matches!(component, Component::Normal(_) | Component::ParentDir);
        if named && fs::symlink_metadata(&next).is_err() {
            break;
        }
        resolved = if named { next.canonicalize()? } else { next };
        rest.next();
    }
    if rest.peek().is_some() && !resolved.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            t!("{0} is not a folder", resolved.display()),
        ));
    }
    for component in rest {
        match component {
            Component::ParentDir => {
                resolved.pop();
            }
            Component::Normal(name) => resolved.push(name),
            _ => {}
        }
    }
    Ok(resolved)
}

fn same_file(a: &Path, b: &Path) -> bool {
    a == b || same_file::is_same_file(a, b).unwrap_or(false) || same_except_case(a, b)
}

/// A path without the difference between upper and lower case.
fn case_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Do two paths that differ only in upper and lower case lead to the same existing file?
///
/// On a network drive under Linux neither the canonical path nor the inode shows it: the
/// system treats both spellings as two files, the server does not.
fn same_except_case(a: &Path, b: &Path) -> bool {
    case_key(a) == case_key(b)
        && fs::symlink_metadata(a).is_ok()
        && fs::symlink_metadata(b).is_ok()
        && !listed_apart(a, b)
}

/// Are both names in the listing of their folder? Then they are two files.
fn listed_apart(a: &Path, b: &Path) -> bool {
    let mut folder = PathBuf::new();
    for (x, y) in a.components().zip(b.components()) {
        if x != y {
            let listed = |name: &OsStr| {
                fs::read_dir(&folder)
                    .is_ok_and(|entries| entries.flatten().any(|e| e.file_name() == name))
            };
            if listed(x.as_os_str()) && listed(y.as_os_str()) {
                return true;
            }
        }
        folder.push(x);
    }
    false
}

/// Output files written in one run, so that a second one with the same name does not
/// replace the first.
///
/// No single sign is enough: the path misses other spellings, the inode is not reliable on
/// network drives and does not exist on Windows.
#[derive(Default)]
pub struct Written {
    /// Found by `case_key`.
    paths: HashMap<String, Vec<PathBuf>>,
    inodes: HashSet<(u64, u64)>,
}

impl Written {
    /// Call it after the file is in place.
    pub fn add(&mut self, path: &Path) {
        let real = path.canonicalize().unwrap_or_else(|_| path.into());
        self.paths.entry(case_key(&real)).or_default().push(real);
        self.inodes.extend(inode(path));
    }

    /// Would writing to `path` hit one of these files?
    ///
    /// A link at `path` is not followed, because the output replaces the link.
    pub fn would_be_hit(&self, path: &Path) -> bool {
        if inode(path).is_some_and(|i| self.inodes.contains(&i)) {
            return true;
        }
        let is_link = fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink());
        let in_folder = || Some(path.parent()?.canonicalize().ok()?.join(path.file_name()?));
        let real = path.canonicalize().ok().filter(|_| !is_link);
        [real, in_folder()].into_iter().flatten().any(|p| {
            let same = self.paths.get(&case_key(&p));
            same.is_some_and(|same| same.iter().any(|w| is_taken_by(&p, w)))
        })
    }
}

/// Which file a name stands for. A link counts as itself.
fn inode(path: &Path) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = fs::symlink_metadata(path).ok()?;
        Some((m.dev(), m.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

/// Would writing to `path` hit the file `written`, whose path is the same except for
/// upper and lower case?
///
/// Asks the file system by creating the file, because Linux may remember for a moment
/// that a name on a network drive was free. The new file is then replaced by the output.
fn is_taken_by(path: &Path, written: &Path) -> bool {
    path == written
        || match File::create_new(path) {
            Ok(_) => false,
            Err(_) => !listed_apart(path, written),
        }
}

/// Is `inner` inside `outer`, or the same folder?
///
/// Compares the identity of every parent folder and not just the text, because one
/// folder can have different names through two mount points.
fn is_inside(inner: &Path, outer: &Path) -> bool {
    inner.ancestors().any(|a| same_file(a, outer))
}

/// Checks before a run that the output folder is separate from the source.
pub fn check_output_folder(source: &Path, output: &Path, recursive: bool) -> Result<(), String> {
    let source = source
        .canonicalize()
        .map_err(|e| t!("cannot read the source {0}: {1}", source.display(), e))?;
    let resolved = resolve(output)
        .map_err(|e| t!("cannot use the output folder {0}: {1}", output.display(), e))?;
    if resolved.exists() && !resolved.is_dir() {
        return Err(t!("the output is not a folder: {0}", output.display()));
    }
    let single_file = !source.is_dir();
    let folder = if single_file {
        source.parent().unwrap_or(&source)
    } else {
        &source
    };
    if same_file(&resolved, folder) {
        return Err(
            t!("the output folder is the source folder. To replace the originals, use the in-place option."),
        );
    }
    if recursive && !single_file {
        if is_inside(&resolved, folder) {
            return Err(t!(
                "the output folder is inside the source folder. The two would mix."
            ));
        }
        if is_inside(folder, &resolved) {
            return Err(t!(
                "the source folder is inside the output folder. The two would mix."
            ));
        }
    }
    Ok(())
}

/// Checks right before writing one file.
///
/// `source_folders` holds the canonical folders of all source files. A symlink deep in
/// the output folder can lead back into the source, which `check_output_folder` does
/// not see.
pub fn check_output_file(
    source: &Path,
    output: &Path,
    source_folders: &HashSet<PathBuf>,
) -> Result<(), String> {
    if same_file(source, output) {
        return Err(t!("the output is the same file as the source - left alone"));
    }
    let folder = output
        .parent()
        .and_then(|p| p.canonicalize().ok())
        .ok_or_else(|| t!("cannot resolve the output folder"))?;
    if source_folders.contains(&folder)
        || source_folders.iter().any(|s| same_except_case(s, &folder))
    {
        return Err(t!(
            "the output folder leads back into the source - left alone"
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------- source state

/// Remembers which file is being read and what state it was in.
///
/// The handle stays open. As long as it does, the system cannot give the identity of
/// this file to a new one.
pub struct SourceState {
    handle: Handle,
    pub bytes: u64,
    modified: Option<SystemTime>,
}

impl SourceState {
    pub fn of(path: &Path) -> io::Result<Self> {
        let handle = Handle::from_path(path)?;
        let metadata = handle.as_file().metadata()?;
        Ok(Self {
            bytes: metadata.len(),
            modified: metadata.modified().ok(),
            handle,
        })
    }

    /// Is the same file still at this path, in the same state?
    pub fn still_holds(&self, path: &Path) -> bool {
        Self::of(path).is_ok_and(|now| {
            now.handle == self.handle && now.bytes == self.bytes && now.modified == self.modified
        })
    }
}

// ---------------------------------------------------------------- temporary file

/// Temporary file next to the target. Unless it is moved into place, it disappears.
pub struct TempFile {
    pub path: PathBuf,
    pub file: Option<File>,
    in_place: bool,
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

impl TempFile {
    /// Creates the file exclusively and never opens an existing one.
    ///
    /// The name does not derive from the target. `a.exr` and `a.EXR` would give the
    /// same name on many file systems, and long names would become too long.
    pub fn next_to(target: &Path) -> io::Result<Self> {
        let folder = target.parent().unwrap_or(Path::new(""));
        loop {
            let nanos = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let path = folder.join(format!(
                "{}-{nanos:x}-{}{TEMP_SUFFIX}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed),
            ));
            match OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(file) => {
                    return Ok(Self {
                        path,
                        file: Some(file),
                        in_place: false,
                    })
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }

    /// Sets the modification time, writes everything to disk and closes the file.
    pub fn finish(&mut self, modified: Option<SystemTime>) -> io::Result<()> {
        if let Some(file) = self.file.take() {
            if let Some(time) = modified {
                // Some network drives cannot do this. The content is not affected.
                let _ = file.set_modified(time);
            }
            sync(&file)?;
        }
        Ok(())
    }

    /// Renames the file to its final name.
    pub fn move_to(mut self, target: &Path) -> io::Result<()> {
        fs::rename(&self.path, target)?;
        self.in_place = true;
        Ok(())
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if !self.in_place {
            self.file = None;
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Saves the folder entry after a rename.
///
/// Without this, the old name can come back after a power failure. Windows has no such
/// call and some network drives reject it. The content is safe at this point, so an
/// error is ignored.
pub fn sync_folder_of(file: &Path) {
    #[cfg(unix)]
    if let Some(folder) = file.parent() {
        let _ = File::open(folder).and_then(|f| sync(&f));
    }
    #[cfg(not(unix))]
    let _ = file;
}

/// fsync. macOS uses F_FULLFSYNC, which many network drives reject. Plain fsync is the
/// fallback there.
fn sync(file: &File) -> io::Result<()> {
    let result = file.sync_all();
    #[cfg(target_vendor = "apple")]
    if result.is_err() {
        use std::os::fd::AsRawFd;
        // SAFETY: the descriptor belongs to `file` and is valid during the call.
        if unsafe { libc::fsync(file.as_raw_fd()) } == 0 {
            return Ok(());
        }
    }
    result
}

/// Gives the successor the permissions and, if possible, the owner of the original.
///
/// Failing is no reason to stop: many network drives manage permissions themselves.
pub fn copy_permissions(from: &Path, to: &Path) {
    let Ok(metadata) = fs::metadata(from) else {
        return;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let owner = (metadata.uid(), metadata.gid());
        if fs::metadata(to).is_ok_and(|m| (m.uid(), m.gid()) != owner) {
            let _ = std::os::unix::fs::chown(to, Some(owner.0), Some(owner.1));
        }
    }
    let _ = fs::set_permissions(to, metadata.permissions());
}

// ---------------------------------------------------------------- copying

const BLOCK: usize = 1024 * 1024;

/// Reads until the buffer is full or the file ends.
fn fill(file: &mut File, buffer: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

pub fn copy_contents(source: &Path, target: &mut File) -> io::Result<()> {
    let mut source = File::open(source)?;
    let mut buffer = vec![0u8; BLOCK];
    loop {
        let n = fill(&mut source, &mut buffer)?;
        if n == 0 {
            return target.flush();
        }
        target.write_all(&buffer[..n])?;
    }
}

pub fn same_contents(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    let (mut block_a, mut block_b) = (vec![0u8; BLOCK], vec![0u8; BLOCK]);
    loop {
        let n = fill(&mut a, &mut block_a)?;
        let m = fill(&mut b, &mut block_b)?;
        if block_a[..n] != block_b[..m] {
            return Ok(false);
        }
        if n == 0 {
            return Ok(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_folder(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("oec_files_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p.canonicalize().unwrap()
    }

    #[test]
    fn upper_and_lower_case_are_told_apart_only_where_the_system_does() {
        let folder = fresh_folder("spelling");
        let (lower, upper) = (folder.join("x").join("f"), folder.join("X").join("f"));
        fs::create_dir_all(folder.join("x")).unwrap();
        fs::write(&lower, b"one").unwrap();
        assert_eq!(same_except_case(&lower, &upper), upper.exists());
        if !upper.exists() {
            fs::create_dir_all(folder.join("X")).unwrap();
            fs::write(&upper, b"two").unwrap();
            assert!(!same_except_case(&lower, &upper));
        }
        assert!(!same_except_case(&lower, &folder.join("x").join("g")));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn temp_names_do_not_collide() {
        let folder = fresh_folder("temp");
        let a = TempFile::next_to(&folder.join("a.exr")).unwrap();
        let b = TempFile::next_to(&folder.join("a.EXR")).unwrap();
        let lower = |t: &TempFile| t.path.to_string_lossy().to_lowercase();
        assert_ne!(lower(&a), lower(&b));
        assert!(is_leftover(&a.path));
        let path = a.path.clone();
        drop(a);
        assert!(!path.exists(), "unused temporary file stays behind");
        drop(b);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn notices_a_changed_source() {
        let folder = fresh_folder("state");
        let p = folder.join("x");
        fs::write(&p, b"one").unwrap();
        let state = SourceState::of(&p).unwrap();
        assert!(state.still_holds(&p));

        // Same size and time, but another file.
        let time = fs::metadata(&p).unwrap().modified().unwrap();
        fs::write(folder.join("y"), b"two").unwrap();
        let y = File::options().write(true).open(folder.join("y")).unwrap();
        y.set_modified(time).unwrap();
        drop(y);
        // A Windows share refuses this while the source is open. Then nothing changed.
        let swapped = fs::rename(folder.join("y"), &p).is_ok();
        assert_eq!(state.still_holds(&p), !swapped, "swap not noticed");
        drop(state);

        let state = SourceState::of(&p).unwrap();
        fs::write(&p, b"longer").unwrap();
        assert!(!state.still_holds(&p), "size not noticed");
        drop(state);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn content_comparison_sees_every_difference() {
        let folder = fresh_folder("content");
        let (a, b) = (folder.join("a"), folder.join("b"));
        let mut data = vec![7u8; BLOCK + 10];
        fs::write(&a, &data).unwrap();
        fs::write(&b, &data).unwrap();
        assert!(same_contents(&a, &b).unwrap());
        data[BLOCK + 9] = 8;
        fs::write(&b, &data).unwrap();
        assert!(!same_contents(&a, &b).unwrap());
        fs::write(&b, &data[..BLOCK]).unwrap();
        assert!(!same_contents(&a, &b).unwrap());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn resolves_folders_that_do_not_exist_yet() {
        let folder = fresh_folder("resolve");
        assert_eq!(
            resolve(&folder.join("new").join("..").join("target")).unwrap(),
            folder.join("target")
        );
        fs::write(folder.join("file"), b"x").unwrap();
        assert!(resolve(&folder.join("file").join("target")).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }
}
