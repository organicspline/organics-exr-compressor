//! Rewrites OpenEXR sequences with lossless compression.
//!
//! Without arguments the window opens (`gui.rs`), with arguments the same work runs on
//! the command line.

// A window application on Windows, so that no console flashes up on a double click.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod files;
mod gui;
mod header_bytes;
mod language;
mod sequence;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use clap::Parser;

use engine::count;

/// Rewrite OpenEXR sequences with lossless compression. Pixels, channels, bit depth
/// and attributes stay the same. Without any arguments a window opens.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Folder with EXR files, or a single file
    source: PathBuf,

    /// Write to this folder, with the same subfolders as the source
    #[arg(short, long, value_name = "FOLDER")]
    out: Option<PathBuf>,

    /// Replace the originals, each one only after its check passed
    #[arg(long)]
    in_place: bool,

    /// Compression method: none, rle, zips, zip or piz
    #[arg(short = 'z', long, default_value = "zip", value_name = "METHOD")]
    compression: String,

    /// Number of files to process at once. 0 chooses a number
    #[arg(short, long, default_value_t = 0, value_name = "N")]
    jobs: usize,

    /// One file at a time, with all cores working on it
    #[arg(long)]
    sequential: bool,

    /// Also rewrite files that already use the chosen method
    #[arg(long)]
    force: bool,

    /// Show what is in the source and stop
    #[arg(long)]
    inspect: bool,

    /// Do not check the output. Not possible with --in-place
    #[arg(long)]
    no_verify: bool,

    /// Ignore subfolders
    #[arg(long)]
    no_recurse: bool,

    /// Do not copy files that are not EXR to the output folder
    #[arg(long)]
    no_extras: bool,
}

/// Connects to the console of the caller, if there is one. A Windows program built for
/// windows has no output otherwise.
#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    // SAFETY: the call takes no pointers. If it fails, there is just no console.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

const FAILED: u8 = 1;
const REFUSED: u8 = 2;

fn command_line(args: &Args) -> u8 {
    let refuse = |reason: &str| {
        eprintln!("REFUSED: {reason}");
        REFUSED
    };
    if !args.inspect && args.out.is_none() && !args.in_place {
        return refuse("choose either --out FOLDER or --in-place.");
    }
    if args.out.is_some() && args.in_place {
        return refuse("--out and --in-place exclude each other.");
    }
    let settings = engine::Settings {
        compression: args.compression.to_ascii_lowercase(),
        force: args.force,
        sequential: args.sequential,
        no_verify: args.no_verify,
    };
    let (out, recursive) = (args.out.as_deref(), !args.no_recurse);
    if let Err(reason) = engine::check_run(&args.source, out, args.in_place, recursive, &settings) {
        return refuse(&reason);
    }

    let findings = engine::find(&args.source, recursive);
    for note in findings.notes() {
        println!("{note}");
    }
    if findings.sequences.is_empty() {
        eprintln!("No EXR files found in {}", args.source.display());
        return FAILED;
    }
    if args.inspect {
        inspect(&findings);
        return if findings.read_errors.is_empty() {
            0
        } else {
            FAILED
        };
    }

    let files = findings.exr_files();
    let threads = match args.jobs {
        0 => engine::recommended_jobs(&files),
        n => n,
    };
    announce(args, &findings, &settings, files.len(), threads);
    let jobs = engine::build_jobs(&findings, &args.source, out, !args.no_extras);
    let print = |text: String, _, _| println!("{text}");
    let never = AtomicBool::new(false);
    let summary = engine::run(&jobs, &findings, &settings, threads, &print, &never);
    if summary.has_errors() || !findings.skipped.is_empty() {
        FAILED
    } else {
        0
    }
}

fn inspect(findings: &engine::Findings) {
    for s in &findings.sequences {
        println!("\n{}", engine::sequence_line(s));
        for line in engine::describe(&s.files[0]) {
            println!("   {line}");
        }
    }
    if !findings.extras.is_empty() {
        println!(
            "\n{} would only be copied ({})",
            count(findings.extras.len(), "other file"),
            engine::size_text(findings.extra_bytes())
        );
        for (path, bytes) in &findings.extras {
            println!("   {}  ({})", path.display(), engine::size_text(*bytes));
        }
    }
}

/// Says what is about to happen.
fn announce(
    args: &Args,
    findings: &engine::Findings,
    settings: &engine::Settings,
    files: usize,
    threads: usize,
) {
    println!(
        "{}, {}, {} -> {}",
        count(findings.sequences.len(), "sequence"),
        count(files, "EXR file"),
        engine::size_text(findings.bytes()),
        settings.compression
    );
    for s in &findings.sequences {
        println!("  {}", engine::sequence_line(s));
    }
    if !findings.extras.is_empty() {
        println!(
            "  {} ({}) {}",
            count(findings.extras.len(), "other file"),
            engine::size_text(findings.extra_bytes()),
            if args.in_place {
                "will be left alone"
            } else if args.no_extras {
                "will NOT be copied, the output folder will have gaps there"
            } else {
                "will be copied unchanged"
            }
        );
    }
    if args.no_verify {
        println!("CAUTION: --no-verify is set, the output will NOT be checked.");
    }
    if args.in_place {
        println!("Originals will be replaced, each one after its check passed.");
    }
    if args.sequential {
        println!("One file at a time, using all cores.");
    } else {
        println!("Up to {} at once.", count(threads, "file"));
    }
    println!("{}", "-".repeat(60));
}

fn main() -> ExitCode {
    if std::env::args_os().count() > 1 {
        attach_console();
        return ExitCode::from(command_line(&Args::parse()));
    }
    if let Err(e) = gui::start() {
        attach_console();
        eprintln!("Could not open the window: {e}");
        return ExitCode::from(FAILED);
    }
    ExitCode::SUCCESS
}
