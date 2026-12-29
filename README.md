<img src="assets/logo.svg" width="96" alt="">

# Organics EXR Compressor

English | [Deutsch](README.de.md) | [Español](README.es.md)

Rewrites OpenEXR sequences with lossless compression and checks every file bit by bit before it replaces anything.

![The window with a list of sequences, the options and the log](docs/screenshot.png)

It is meant for renders that were written without compression. There is a window and a command line, both do the same work. Only `--force` and `--sequential` are missing in the window.

| It does | It does not |
|---|---|
| Compress with `rle`, `zips`, `zip` or `piz`, or remove compression with `none` | Write lossy methods such as `dwaa` or `b44` |
| Keep all parts, layers, channel names, Cryptomatte manifests and other attributes | Change bit depth, resolution or color |
| Keep the bit depth of every channel: half, float or uint | Compress deep EXR or subsampled channels |
| Write to a new folder or replace the originals | Make a backup |
| Copy everything else in the folder unchanged | Follow symlinks |

No telemetry and no network access of its own. Your files can be on a network drive.

## Read this first

- **Keep a backup, above all before you replace originals.** This is version 0.1.0. The check catches many mistakes, but it is software too.
- **An output folder is the safer way.** The source is then only read. Compare a few frames in your compositing program before you delete anything.
- **Replacing cannot be undone.** Each original is replaced right after its own check. If you cancel in the middle, a part of the sequence is compressed and the rest is not. That is not a problem for programs that read EXR, but good to know.
- **Do not run it on frames that are still being rendered.** A file that changes during the work is left alone and reported. A tiny gap remains between the last look and the replacement.
- **Replacing needs free space** for as many files as are processed at once, because every new file is written next to the original first.

## Install

There are two ways: a finished download for macOS and Windows, or your own build from source. Both give you the same program.

### Download

1. Open the [latest release](https://github.com/organicspline/organics-exr-compressor/releases/latest) and load the file for your system: `macos.zip` for macOS 11 or newer, on Apple silicon and Intel, or `windows-x64.zip` for 64-bit Windows.
2. Unpack it completely. The folder contains the program and the license texts. On a Mac, move the app into "Applications".
3. Start it. The first start brings a warning, because the program is not signed with a paid certificate from Apple or Microsoft.

**macOS:** Close the warning. Open System Settings, "Privacy & Security", scroll down to "Security" and choose "Open Anyway". The button is there for about an hour after the first try. [Apple's description](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac)

**Windows:** In the window "Windows protected your PC", choose "More info" and then "Run anyway". A company computer or Smart App Control in Windows 11 can block unsigned programs completely. Do not switch that protection off for this tool.

**Check the file.** The warning is right: neither Apple nor Microsoft has checked this program. What you can check is whether the file was built by GitHub from the public source. That needs the [GitHub CLI](https://cli.github.com), signed in to any account:

```text
gh attestation verify organics-exr-compressor-0.1.0-macos.zip --repo organicspline/organics-exr-compressor
```

It must end without an error. Take the program only from this page. If you would rather not trust a finished file, build it yourself.

### Build it yourself

This also works on Linux. You need [Rust](https://rustup.rs) 1.95 or newer:

```text
git clone https://github.com/organicspline/organics-exr-compressor
cd organics-exr-compressor
cargo build --release
```

The build takes about 700 MB in the folder `target`, which you can delete afterwards if you keep the program somewhere else.

The program is then `target/release/organics-exr-compressor`, on Windows with `.exe`. It is a single file that you can put anywhere. On Windows, Rust also needs the C++ build tools of Visual Studio, `rustup` tells you about them. On Linux the folder dialog needs a desktop with XDG portals.

With a coding agent such as Claude Code you can also open the repository and ask it to follow [`skills/setup/SKILL.md`](skills/setup/SKILL.md). It builds the program with you and tries it on copies of a few frames.

To remove it, delete the app or the file. It stores no settings.

## Use

### Window

Start the program without arguments. The window starts in English. The menu on the right switches it to German or Spanish until you close it. The log of a finished run keeps its language. Error texts of your system and of the EXR library stay as they are, and the command line is always English.

1. Choose the source folder. The sequences in it appear in the list, with missing frames and files of unusual size. Image size, channels and compression are read from the first frame only.
2. Choose an output folder, or tick "Replace the originals (no output folder)".
3. Press "Compress" and confirm.

If you close the window during a run, it asks first and then finishes the current files.

### Command line

The examples call the program by its name. That works if its folder is in your `PATH`. Otherwise write the full path, such as `target/release/organics-exr-compressor`. In the Mac download the program is inside the app: `"/Applications/Organics EXR Compressor.app/Contents/MacOS/organics-exr-compressor"`.

```text
organics-exr-compressor renders --inspect
organics-exr-compressor renders -o renders_zip
organics-exr-compressor renders/beauty.0001.exr -o test
organics-exr-compressor renders --in-place
```

| Option | Meaning |
|---|---|
| `-o`, `--out FOLDER` | write to this folder, with the same subfolders |
| `--in-place` | replace the originals. Starts at once, without a question |
| `-z`, `--compression METHOD` | `none`, `rle`, `zips`, `zip` (default) or `piz` |
| `-j`, `--jobs N` | files at once. By default chosen from the number of cores and the size of the files |
| `--sequential` | one file at a time, with all cores working on it |
| `--force` | also rewrite files that already use the chosen method |
| `--inspect` | show what is in the source and stop. Details come from the first frame of each sequence |
| `--no-verify` | skip the check. Not possible with `--in-place` |
| `--no-recurse` | ignore subfolders |
| `--no-extras` | do not copy files that are not EXR |

Exit codes: `0` finished, `1` at least one file or folder failed, or symlinks and special files were left out of a run, `2` refused before anything was written.

On Windows the program is a window application. A shell does not wait for it and shows the prompt too early. Use `start /wait` in cmd or `Start-Process -Wait` in PowerShell if you need the exit code.

### Speed and network drives

How long a run takes depends on three settings.

**Method.** All of them are lossless. They differ in size and time.

| Method | How it works | When to use it |
|---|---|---|
| `zip` | zip, 16 lines at a time | the default and the usual choice for renders |
| `zips` | zip, one line at a time | if your program reads single lines. Files are often a little larger than with `zip` |
| `piz` | wavelet | often good for grainy images |
| `rle` | run-length encoding | very fast, but saves little |
| `none` | no compression | if a program cannot read compressed files |

**Files at once.** "automatic" takes the number of cores minus two, at most 16. With files above 300 MB it takes at most 4, above 800 MB at most 2, because each of them is held in memory twice. To choose the number yourself, untick "automatic" and enter it, or use `-j` on the command line.

**One file with all cores.** `--sequential` takes one file at a time and lets all cores work on it. That needs the least memory and suits single, very large files. It exists only on the command line.

**On a network drive** the connection usually sets the pace, not the processor. The whole original travels to your computer, the smaller new file travels back, and for the check it is read once more. "automatic" does not know how fast your connection is. If a run is slow or others in the network notice it, try fewer files at once, such as 2 or 4. If the processor has little to do and the connection is fast, try more. On Windows the window shows "network drive" next to the number when the source folder is on one. macOS and Linux do not show that, but the same advice applies.

Skipping the check saves the second reading. You can only do that with an output folder, and it is the wrong place to save time if you want to delete the originals afterwards.

### Example

This makes two test frames and compresses them. You need the source for it, and about 300 MB of space:

```text
cargo run --release --example make_test_frames -- frames 2
cargo run --release --bin organics-exr-compressor -- frames -o frames_zip
```

The end of the output, the times depend on your computer:

```text
done: 2 compressed, 0 unchanged, 0 failed
time: 0.8 s   throughput: 310.7 MB/s   (2 files)
before: 245.2 MB   after: 42.4 MB   saved: 202.8 MB (82.7%)
```

The test frames are easy to compress. [What this says about real renders](#measurements)

### What ends up in the output folder

The output folder should be able to stand in for the source. Files that already use the chosen method, deep EXR, broken EXR and all other formats are copied unchanged. Files with the same name in the output folder are overwritten, and the summary says how many. What could not be read and which symlinks were left out is listed, and the summary calls the output incomplete.

The program refuses to start if the output folder is the source, lies inside it or contains it. With `--no-recurse` and for a single file, only the source folder itself is refused. That also works through symlinks, other spellings and relative paths.

## How the check works

1. The new file gets a unique temporary name next to its target and is saved to disk with `fsync`.
2. It is read again and compared with the original: parts, sizes, channel names, bit depths, attributes and all pixels. Pixels are compared as bits, not as numbers. That matters for NaN, which is never equal to itself, and for -0.0, which equals 0.0.
3. The attributes in the header are compared a second time as raw bytes, without the EXR library.
4. The program looks whether the source changed in the meantime.
5. Only then the new file is renamed to its final name.

If a step fails, the new file is deleted, the original stays, and the file is reported as an error. Files that are only copied are compared byte by byte.

**What the check cannot see:** writing and reading use the same library, [exr](https://github.com/johannesvollmer/exrs). A mistake that it makes the same way in both directions with the pixels would go unnoticed. [`tests/crosscheck.py`](tests/crosscheck.py) compares two folders with the official OpenEXR library instead. The new file is also usually read from the memory of the system and not from the disk itself.

## Limits

- **Deep EXR and subsampled channels** cannot be read by the library. Such files are copied or left alone.
- **Multipart files whose parts disagree** on display window, pixel aspect ratio, time code or chromaticities are not rewritten. The library keeps these values only once per file and would lose the others.
- **Lossy sources** such as `dwaa` can be rewritten without loss. The files usually grow, and the pixels are the ones that this library decodes. Another decoder may give slightly different values.
- **When replacing**, permissions and modification time are kept where the system allows it. Access control lists, extended attributes such as Finder tags, and on Windows the owner are not.
- **Hardlinks:** the other names of a replaced file keep pointing to the old, uncompressed version. No space is saved then.
- **Symlinks** inside the source are neither followed nor copied. The source folder itself may be a symlink.
- **After Ctrl+C, a crash or a power failure** files ending in `.exr-compressor.tmp` can stay behind, next to the originals or in the output folder. Start the same command again to finish the work. In the source they are recognised and not copied. You can delete them when no run is active.
- **Network drives:** the automatic tests also run on an SMB share, on Windows and on Linux. Both ends are the same computer there, so this says nothing about speed or about a connection that breaks. Other systems such as NFS, and a Mac with a network drive, are not tested.
- **Not tested:** real deep files. The automatic tests run on Windows, Linux and macOS, on Windows without the cases for symlinks and unreadable files. The window was tried on macOS and Windows, not on Linux.
- **Translations:** an AI model wrote the German and Spanish README and the texts of the window in these languages. No native speaker has checked them yet. If they differ, the English text counts.

## Measurements

12 synthetic frames, 1920x1080, 22 channels (13 half, 9 float), 1.4 GB in total, on an Apple silicon laptop. Median of three runs, 8 files at once. The laptop was also doing other work, and the source files were already in memory.

| Method | Size after | Time with check | Time without |
|---|---|---|---|
| `rle` | 1.1 GB, 77 % | 0.9 s | 0.7 s |
| `zips` | 261 MB, 18 % | 1.7 s | 1.5 s |
| `zip` | 255 MB, 17 % | 2.2 s | 1.7 s |
| `piz` | 794 MB, 54 % | 4.3 s | 2.4 s |

**These numbers predict nothing about real renders.** The frames are smooth gradients with a little noise. How much you save depends on your images, and on a network drive the connection decides about the time. Try a few of your own frames.

To repeat this: `cargo run --release --example make_test_frames -- frames`

## Related tools

- [`oiiotool`](https://openimageio.readthedocs.io) from OpenImageIO converts between many formats and can set the compression with `--compression`. It also does color, resizing and much more.
- [`exrmetrics`](https://openexr.com) from OpenEXR measures compression methods, and with `--convert -z zip` it rewrites a file.
- [`exrheader` and `exrcheck`](https://openexr.com) from OpenEXR print the attributes of a file and check whether it is valid.

These work on the files you name. This tool adds the handling of whole folders, the comparison and the safe replacement.

## Contributing

Most useful are files that are rejected or reported as wrong although they are fine. Please attach only files that you may share. This is a free side project without a promise of support. For security problems see [SECURITY.md](SECURITY.md).

## License

[Apache-2.0](LICENSE). The licenses of the packages and fonts inside the program are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Not affiliated with the OpenEXR project or the Academy Software Foundation.
