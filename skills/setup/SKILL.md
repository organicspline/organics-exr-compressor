---
name: setup
description: Build the Organics EXR Compressor from source with the user and try it on copies of a few frames.
disable-model-invocation: true
---

# Set up the EXR compressor

The repository root is two folders above this file. This is the way from source. If the user only wants the program, name the finished download for macOS and Windows, see "Install" in `README.md`. Never open a blocked download for them or switch off a protection of the system.

1. **Look.** Find out the operating system and run `cargo --version`. The program needs Rust 1.95 or newer. If Rust is missing or too old, tell the user how to get it from https://rustup.rs and wait. Do not install it yourself without a yes. Done when you can name the system and the Rust version.
2. **Build.** Run `cargo build --release` in the repository root, then `cargo test`. Report failures as they are, with the output. The program is then `target/release/organics-exr-compressor`, on Windows with `.exe`. The tests take about 2 GB more in `target/debug`. Done when both have finished.
3. **Show.** Ask for a folder with EXR files and run the program with `--inspect`. If the user has none at hand, make two test frames with `cargo run --release --example make_test_frames -- frames 2`. On Windows, start the program with `Start-Process -Wait` in PowerShell, otherwise the shell does not wait for it. This only reads. Explain in a few sentences what is in there: sequences, missing frames, current compression, files that would only be copied.
4. **Try on copies.** Copy three to five frames to a new temporary folder and compress that copy with `-o` into another new folder. Report sizes, time and every line that contains `SKIP`, `ERROR`, `WARNING`, `LEFTOVER` or `CAUTION`. Ask the user to open a result in their own program.
5. **Hand over.** Give the user the full command for their folder, with `-o`. Let them start it themselves.

Never run `--in-place` on the user's files, not even when it seems to be what they want. Explain that it replaces originals and cannot be undone, ask whether there is a backup, and leave that command to the user. Never delete originals or results.
