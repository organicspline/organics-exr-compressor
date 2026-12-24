# Security

The program reads image files, and image files can come from anyone. It uses the Rust library `exr` for that. A crash on a broken file is caught, reported as an error for that file, and the run goes on. Running out of memory on a file with huge sizes in its header is not caught.

**Please report privately** through "Report a vulnerability" in the Security tab of this repository, not in a public issue. Useful reports: a source file that gets lost or changed without an error message, a way around the output folder checks, or an EXR that makes the program do more than fail.

A file that is rejected although it is fine is a normal bug. A public issue is fine for that.

This is a free side project. There is no guaranteed response time. Only the latest version gets fixes.
