# Maintaining

For the person who runs this repository. Users do not need this page.

## A release

1. Set the version in `Cargo.toml` and `Cargo.lock`, the date in `CHANGELOG.md` and the file names in the three READMEs. Merge that to `main` and wait until the workflow "test" is green.
2. Tag exactly that commit:

   ```sh
   git tag v0.1.0
   git push origin v0.1.0
   ```

3. The workflow "release" runs all tests, builds for macOS and Windows, tries both files on fresh computers and creates a draft. It stops if the tag does not fit the version, if the tag was moved, or if there already is a release or a draft.
4. Load all files of the draft into one folder and check them:

   ```sh
   gh attestation verify organics-exr-compressor-0.1.0-macos.zip --repo organicspline/organics-exr-compressor --source-ref refs/tags/v0.1.0
   gh attestation verify organics-exr-compressor-0.1.0-windows-x64.zip --repo organicspline/organics-exr-compressor --source-ref refs/tags/v0.1.0
   shasum -a 256 -c SHA256SUMS
   ```

   Then try exactly these files on a Mac and on Windows, loaded with a browser so that the warnings of the first start appear: every button, all three languages, a whole run, cancelling, and closing the window during a run.
5. Publish the draft. After that, tag and files are locked.

If something is wrong with a draft, delete the draft. If it is already published, leave it and make a new version.

Review every change to `.github`, `build.rs` and `scripts/package.py` line by line. That is where a stranger could change what others download.
