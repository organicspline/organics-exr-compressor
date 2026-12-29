# Working on this repository

A Rust program that rewrites OpenEXR files with lossless compression. People run it on renders that exist only once, so losing a file is the worst possible bug.

- `src/engine.rs` finds, compresses, checks and copies. `src/files.rs` holds everything that protects source files. `src/header_bytes.rs` compares attributes without the exr crate. `src/sequence.rs` splits file names. `src/main.rs` and `src/gui.rs` only call the engine. `src/language.rs` holds the German and Spanish texts of the window.
- Before every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. Watch a new test fail once before you count it.
- Tests create their own files. Never add real renders, and no names or paths from real projects.
- Every write goes through `TempFile` and `put_in_place`. Never write to a target path directly.
- Originals are only replaced after the check. There is no option to skip that, and there should be none.
- Only lossless methods can be written. Cryptomatte, depth and normals break with lossy ones.
- Compare pixels as bits, never as numbers.
- The exr crate keeps some attributes once per file and adjusts others while reading. Do not trust a comparison that uses only this crate.
- `WalkDir` must not follow symlinks.
- What the program leaves out has to be reported.
- Every text that the window can show goes through `t!("...")` with a German and a Spanish translation in `src/language.rs`. The window starts in English, the command line stays English.
- Never open the window in tests. `gui.rs` shows how to draw a frame without one.
- After a change in `Cargo.lock` run `python3 scripts/third-party-licenses.py`.
- `scripts/package.py` makes the downloads, `.github/workflows/release.yml` runs it for a tag. How to release: `docs/maintaining.md`.
- Every change to limits or options also changes the README.
- Use the plain hyphen everywhere, except in license texts.
- README.md is the original. After a change, update README.de.md and README.es.md too, then the comment in their first line: the first 12 characters of `git hash-object README.md`.
