//! Find sequences, set the compression, write, check, replace.
//!
//! The command line (`main.rs`) and the window (`gui.rs`) both go through here, so
//! they behave the same.
//!
//! All parts, channels and channel names, the bit depth of every channel and all
//! attributes stay as they are. Before a file is replaced, the new file is read again
//! and compared with the original.

use std::collections::{BTreeMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use exr::meta::attribute::SampleType;
use exr::meta::MetaData;
use exr::prelude::*;
use rayon::prelude::*;
use walkdir::WalkDir;

use crate::files::{self, SourceState, TempFile};
use crate::language::t;
use crate::{header_bytes, language, sequence};

/// Failures are plain sentences for the user.
type Outcome<T> = std::result::Result<T, String>;

// ---------------------------------------------------------------- compression methods

/// Methods that can be written, in the order of the selection list.
///
/// Lossless ones only. Cryptomatte stores exact IDs as floating point numbers, and a
/// lossy method shifts them. The same goes for depth, normals and motion vectors.
/// Guessing from channel names would miss some of them.
pub const METHODS: [&str; 5] = ["none", "rle", "zips", "zip", "piz"];

pub fn method_description(name: &str) -> String {
    match name {
        "none" => t!("no compression"),
        "rle" => t!("run-length encoding, weak, very fast"),
        "zips" => t!("zip, one line at a time"),
        "zip" => t!("zip, 16 lines at a time, the usual choice for renders"),
        "piz" => t!("wavelet, often good for grainy images"),
        _ => String::new(),
    }
}

pub fn method_from_name(name: &str) -> Option<Compression> {
    Some(match name {
        "none" => Compression::Uncompressed,
        "rle" => Compression::RLE,
        // OpenEXR calls one line per block "zips" and 16 lines "zip".
        "zips" => Compression::ZIP1,
        "zip" => Compression::ZIP16,
        "piz" => Compression::PIZ,
        _ => return None,
    })
}

/// Name of the method a file already uses. A source may be lossy.
fn method_name(c: Compression) -> &'static str {
    match c {
        Compression::Uncompressed => "none",
        Compression::RLE => "rle",
        Compression::ZIP1 => "zips",
        Compression::ZIP16 => "zip",
        Compression::PIZ => "piz",
        Compression::PXR24 => "pxr24",
        Compression::B44 => "b44",
        Compression::B44A => "b44a",
        Compression::DWAA(_) => "dwaa",
        Compression::DWAB(_) => "dwab",
        _ => "unknown",
    }
}

// ---------------------------------------------------------------- text helpers

/// Seconds as text: with one decimal below a minute, then m:ss.
pub fn duration_text(seconds: f64) -> String {
    if seconds < 60.0 {
        return format!("{seconds:.1} s");
    }
    let total = seconds.round() as u64;
    let (minutes, s) = (total / 60, total % 60);
    if minutes < 60 {
        format!("{minutes}:{s:02} min")
    } else {
        format!("{}:{:02}:{s:02} h", minutes / 60, minutes % 60)
    }
}

pub fn size_text(bytes: u64) -> String {
    let mut value = bytes as f64;
    if value < 1024.0 {
        return format!("{bytes} B");
    }
    let mut unit = "";
    for u in ["KB", "MB", "GB", "TB"] {
        value /= 1024.0;
        unit = u;
        if value < 1024.0 {
            break;
        }
    }
    format!("{value:.1} {unit}")
}

/// "1 file", "2 files", in the language of the window.
pub fn count(n: usize, word: &str) -> String {
    let plural = if n == 1 { "" } else { "s" };
    language::fill(&format!("{{0}} {word}{plural}"), &[&n])
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Is this canonical Windows path on a network drive?
///
/// Canonical paths start with `\\?\` for local drives as well, network drives with
/// `\\?\UNC\`.
fn is_unc(canonical: &str) -> bool {
    canonical.starts_with(r"\\?\UNC\")
        || (canonical.starts_with(r"\\")
            && !canonical.starts_with(r"\\?\")
            && !canonical.starts_with(r"\\.\"))
}

/// True for a folder on a Windows network drive. Other systems do not show in the path
/// whether a folder is on the network, so the answer there is always false.
pub fn is_network_path(path: &Path) -> bool {
    cfg!(windows)
        && path
            .canonicalize()
            .is_ok_and(|p| is_unc(&p.to_string_lossy()))
}

// ---------------------------------------------------------------- finding files

/// Header data of one file for the listing.
#[derive(Debug, Clone, Default)]
pub struct HeaderInfo {
    pub width: usize,
    pub height: usize,
    pub depth: String,
    pub channels: usize,
    /// Method the source uses now.
    pub compression: String,
    pub deep: bool,
    pub readable: bool,
}

#[derive(Debug, Clone)]
pub struct Sequence {
    /// Display name such as `beauty.####.exr`.
    pub pattern: String,
    /// Folder relative to the source. Empty for the source folder itself.
    pub folder: PathBuf,
    pub files: Vec<PathBuf>,
    pub range: Option<(u32, u32)>,
    pub missing: Vec<u32>,
    pub bytes: u64,
    pub outliers: usize,
    /// From the first file. Reading every header would make the listing slow, above all
    /// on a network drive.
    pub header: HeaderInfo,
}

/// What a source folder contains.
#[derive(Debug, Clone, Default)]
pub struct Findings {
    pub sequences: Vec<Sequence>,
    /// Everything that is not an `.exr`, with its size.
    pub extras: Vec<(PathBuf, u64)>,
    /// Folders and files that could not be read, as finished text.
    pub read_errors: Vec<String>,
    /// Symlinks, pipes and the like. Neither read nor copied.
    pub skipped: Vec<PathBuf>,
    /// Temporary files of interrupted runs. They are not part of the material.
    pub leftovers: Vec<PathBuf>,
}

impl Findings {
    pub fn exr_files(&self) -> Vec<PathBuf> {
        self.sequences
            .iter()
            .flat_map(|s| s.files.clone())
            .collect()
    }

    /// Size of the EXR files only, without the extras.
    pub fn bytes(&self) -> u64 {
        self.sequences.iter().map(|s| s.bytes).sum()
    }

    pub fn extra_bytes(&self) -> u64 {
        self.extras.iter().map(|(_, bytes)| *bytes).sum()
    }

    /// Everything the run will leave out, one line each.
    pub fn notes(&self) -> Vec<String> {
        let errors = self.read_errors.iter().map(|e| t!("READ ERROR: {0}", e));
        let skipped = self
            .skipped
            .iter()
            .map(|p| t!("SKIPPED (symlink or not a regular file): {0}", p.display()));
        let leftovers = self.leftovers.iter().map(|p| {
            t!(
                "LEFTOVER of an interrupted run, left alone: {0}",
                p.display()
            )
        });
        errors.chain(skipped).chain(leftovers).collect()
    }
}

/// Reads a folder and splits it into sequences and other files.
///
/// `source` may also be a single file, which gives a sequence of one frame.
pub fn find(source: &Path, recursive: bool) -> Findings {
    let base = if source.is_dir() {
        source
    } else {
        source.parent().unwrap_or(Path::new(""))
    };
    let mut findings = Findings::default();
    let mut groups: BTreeMap<(PathBuf, String, String), Vec<PathBuf>> = BTreeMap::new();

    // Symlinks are not followed. The files behind them would be copied from a place
    // nobody chose. Whatever is left out gets reported: an output folder with silent
    // gaps would look complete.
    let depth = if recursive { usize::MAX } else { 1 };
    for entry in WalkDir::new(source).max_depth(depth) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                findings.read_errors.push(e.to_string());
                continue;
            }
        };
        let path = entry.path();
        // The source itself may be a symlink to a folder.
        if entry.file_type().is_dir() || (entry.depth() == 0 && path.is_dir()) {
            continue;
        }
        // The listing of some network drives calls a symlink a regular file.
        let regular =
            entry.file_type().is_file() && path.symlink_metadata().map_or(true, |m| m.is_file());
        if !regular {
            findings.skipped.push(entry.into_path());
        } else if files::is_leftover(path) {
            findings.leftovers.push(entry.into_path());
        } else if path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("exr"))
        {
            let parts = sequence::split_name(&file_name(path));
            let folder = path
                .parent()
                .and_then(|d| d.strip_prefix(base).ok())
                .unwrap_or(Path::new(""))
                .to_path_buf();
            groups
                .entry((folder, parts.stem, parts.separator))
                .or_default()
                .push(entry.into_path());
        } else {
            let bytes = entry.metadata().map_or(0, |m| m.len());
            findings.extras.push((entry.into_path(), bytes));
        }
    }
    findings.extras.sort();
    findings.skipped.sort();
    findings.leftovers.sort();
    findings.sequences = groups
        .into_iter()
        .map(|((folder, ..), files)| describe_sequence(folder, files))
        .collect();
    findings
}

fn describe_sequence(folder: PathBuf, mut files: Vec<PathBuf>) -> Sequence {
    files.sort();
    let first = file_name(&files[0]);
    let frames: Vec<u32> = files
        .iter()
        .filter_map(|p| sequence::split_name(&file_name(p)).frame)
        .collect();
    let sizes: Vec<u64> = files
        .iter()
        .map(|p| std::fs::metadata(p).map_or(0, |m| m.len()))
        .collect();
    Sequence {
        pattern: sequence::pattern(&sequence::split_name(&first), &first),
        folder,
        range: frames
            .iter()
            .min()
            .copied()
            .zip(frames.iter().max().copied()),
        missing: sequence::missing_frames(&frames),
        bytes: sizes.iter().sum(),
        outliers: sequence::size_outliers(&sizes).len(),
        header: read_header(&files[0]),
        files,
    }
}

/// How many files to process at once.
///
/// The cores set the upper limit, the largest file lowers it: every worker holds its
/// file in memory twice.
pub fn recommended_jobs(files: &[PathBuf]) -> usize {
    const MB: u64 = 1024 * 1024;
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let limit = cores.saturating_sub(2).clamp(1, 16);
    let largest = files
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .max()
        .unwrap_or(0);
    if largest > 800 * MB {
        limit.min(2)
    } else if largest > 300 * MB {
        limit.min(4)
    } else {
        limit
    }
}

// ---------------------------------------------------------------- headers

fn depth_name(t: SampleType) -> &'static str {
    match t {
        SampleType::F16 => "half",
        SampleType::F32 => "float",
        SampleType::U32 => "uint",
    }
}

/// Reads the header without decoding any pixels.
pub fn read_header(path: &Path) -> HeaderInfo {
    let Ok(meta) = MetaData::read_from_file(path, false) else {
        return HeaderInfo::default();
    };
    let Some(first) = meta.headers.first() else {
        return HeaderInfo::default();
    };
    let depths: HashSet<&str> = meta
        .headers
        .iter()
        .flat_map(|h| h.channels.list.iter().map(|c| depth_name(c.sample_type)))
        .collect();
    HeaderInfo {
        width: first.layer_size.width(),
        height: first.layer_size.height(),
        depth: match depths.len() {
            1 => depths.into_iter().collect(),
            _ => t!("mixed"),
        },
        channels: meta.headers.iter().map(|h| h.channels.list.len()).sum(),
        compression: method_name(first.compression).to_string(),
        deep: meta.headers.iter().any(|h| h.deep),
        readable: true,
    }
}

/// Describes the structure of an EXR as lines of text. Reads only the header.
pub fn describe(path: &Path) -> Vec<String> {
    let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
    let mut lines = vec![format!("{}  ({})", file_name(path), size_text(bytes))];
    let meta = match MetaData::read_from_file(path, false) {
        Ok(meta) => meta,
        Err(e) => {
            lines.push(t!("cannot read the file: {0}", e));
            return lines;
        }
    };

    lines.push(t!("parts: {0}", meta.headers.len()));
    for (i, h) in meta.headers.iter().enumerate() {
        let name = h.own_attributes.layer_name.as_ref().map(|t| t.to_string());
        lines.push(String::new());
        lines.push(format!(
            "[{i}] {}  {}x{}   {}   {}{}",
            name.unwrap_or_else(|| t!("(no name)")),
            h.layer_size.width(),
            h.layer_size.height(),
            t!("compression: {0}", method_name(h.compression)),
            t!("channels: {0}", h.channels.list.len()),
            if h.deep { "   DEEP" } else { "" }
        ));
        for depth in ["half", "float", "uint"] {
            let names: Vec<String> = h
                .channels
                .list
                .iter()
                .filter(|c| depth_name(c.sample_type) == depth)
                .map(|c| c.name.to_string())
                .collect();
            if !names.is_empty() {
                lines.push(format!(
                    "   {depth:<5} ({:>2}): {}",
                    names.len(),
                    names.join(", ")
                ));
            }
        }
        let mut extra: Vec<String> = h
            .own_attributes
            .other
            .keys()
            .map(|k| k.to_string())
            .collect();
        if !extra.is_empty() {
            extra.sort();
            lines.push(format!(
                "   {}",
                t!("more attributes: {0}", extra.join(", "))
            ));
        }
    }
    lines
}

/// The line for one sequence, the same in the window and on the command line.
pub fn sequence_line(s: &Sequence) -> String {
    let name = if s.folder.as_os_str().is_empty() {
        s.pattern.clone()
    } else {
        format!("{}/{}", s.folder.display(), s.pattern)
    };
    let range = match s.range {
        Some((a, b)) if a == b => a.to_string(),
        Some((a, b)) => format!("{a}-{b}"),
        None => "-".to_string(),
    };
    let h = &s.header;
    let content = if !h.readable {
        t!("cannot read the first file")
    } else if h.deep {
        t!("DEEP - will not be compressed")
    } else {
        format!(
            "{}x{}  {:<5} {:>11}  {:<5}",
            h.width,
            h.height,
            h.depth,
            count(h.channels, "channel"),
            h.compression
        )
    };
    let mut line = format!(
        "{name:<32} {:>11}  {range:<12} {content}  {:>9}",
        count(s.files.len(), "frame"),
        size_text(s.bytes)
    );
    if !s.missing.is_empty() {
        let list: Vec<String> = s.missing.iter().take(10).map(|n| n.to_string()).collect();
        line.push_str(&format!("  {}", t!("MISSING: {0}", list.join(", "))));
        if s.missing.len() > 10 {
            line.push_str(&format!(" {}", t!("(+{0} more)", s.missing.len() - 10)));
        }
    }
    if s.outliers > 0 {
        line.push_str(&format!(
            "  {}",
            t!("UNUSUAL SIZE: {0}", count(s.outliers, "file"))
        ));
    }
    line
}

// ---------------------------------------------------------------- comparing images

// The exr crate returns every channel with its resolution levels, even if there is
// only one.
type AnyImage = Image<Layers<AnyChannels<Levels<FlatSamples>>>>;

/// The raw bytes of one resolution level, together with the bit depth.
fn sample_bytes(samples: &FlatSamples) -> (SampleType, &[u8]) {
    match samples {
        FlatSamples::F16(v) => (SampleType::F16, bytemuck::cast_slice(v)),
        FlatSamples::F32(v) => (SampleType::F32, bytemuck::cast_slice(v)),
        FlatSamples::U32(v) => (SampleType::U32, bytemuck::cast_slice(v)),
    }
}

/// Compares two images bit by bit.
///
/// Pixels are compared as bytes and not as numbers. NaN is never equal to itself, so an
/// exact copy with NaN pixels would look broken. The other way round, 0.0 equals -0.0
/// although the bits differ.
fn compare_images(original: &AnyImage, written: &AnyImage) -> Outcome<()> {
    let (a, b) = (&original.layer_data, &written.layer_data);
    if a.len() != b.len() {
        return Err(t!("number of parts differs ({0} -> {1})", a.len(), b.len()));
    }
    if original.attributes != written.attributes {
        return Err(t!("image attributes differ"));
    }
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        if a.attributes != b.attributes {
            return Err(t!("part {0}: attributes differ", i));
        }
        if a.size != b.size {
            return Err(t!(
                "part {0}: size {1} -> {2}",
                i,
                format!("{:?}", a.size),
                format!("{:?}", b.size)
            ));
        }
        let (a, b) = (&a.channel_data.list, &b.channel_data.list);
        if a.len() != b.len() {
            return Err(t!(
                "part {0}: number of channels {1} -> {2}",
                i,
                a.len(),
                b.len()
            ));
        }
        for (a, b) in a.iter().zip(b) {
            if a.name != b.name {
                return Err(t!("part {0}: channel name {1} -> {2}", i, a.name, b.name));
            }
            if a.sampling != b.sampling {
                return Err(t!("part {0}, channel {1}: sampling differs", i, a.name));
            }
            let levels =
                |c: &AnyChannel<Levels<FlatSamples>>| c.sample_data.levels_as_slice().len();
            let same = levels(a) == levels(b)
                && a.sample_data
                    .levels_as_slice()
                    .iter()
                    .zip(b.sample_data.levels_as_slice())
                    .all(|(x, y)| sample_bytes(x) == sample_bytes(y));
            if !same {
                return Err(t!(
                    "part {0}, channel {1}: pixels or bit depth differ",
                    i,
                    a.name
                ));
            }
        }
    }
    Ok(())
}

/// Attributes that differ between parts although the format shares them.
///
/// The exr crate keeps them once per image and takes the values of the first part. The
/// others would be lost in a rewritten file.
fn differing_shared_attributes(meta: &MetaData) -> Vec<String> {
    let Some((first, others)) = meta.headers.split_first() else {
        return Vec::new();
    };
    let a = &first.shared_attributes;
    let differs = |same: &dyn Fn(&ImageAttributes) -> bool| {
        others.iter().any(|h| !same(&h.shared_attributes))
    };
    [
        (
            "displayWindow".to_string(),
            differs(&|b| a.display_window == b.display_window),
        ),
        (
            "pixelAspectRatio".to_string(),
            differs(&|b| a.pixel_aspect.to_bits() == b.pixel_aspect.to_bits()),
        ),
        (
            "timeCode".to_string(),
            differs(&|b| a.time_code == b.time_code),
        ),
        (
            "chromaticities".to_string(),
            differs(&|b| a.chromaticities == b.chromaticities),
        ),
        (
            t!("other time code or chromaticity attributes"),
            differs(&|b| a.other == b.other),
        ),
    ]
    .into_iter()
    .filter_map(|(name, differs)| differs.then_some(name))
    .collect()
}

// ---------------------------------------------------------------- processing one file

#[derive(Clone)]
pub struct Settings {
    pub compression: String,
    /// Rewrite files that already use the chosen method.
    pub force: bool,
    /// One file at a time, with all cores working on it.
    pub sequential: bool,
    /// Skip the check. Never allowed when replacing originals.
    pub no_verify: bool,
}

/// What to do with a file.
#[derive(Debug, Clone)]
pub enum Job {
    Compress(PathBuf, PathBuf),
    /// Copy unchanged: other formats and deep EXR.
    Copy(PathBuf, PathBuf),
    /// Replace the original. A separate variant instead of "source equals output", so
    /// that no choice of output folder can ever lead to replacing.
    Replace(PathBuf),
}

impl Job {
    fn source(&self) -> &Path {
        match self {
            Job::Compress(s, _) | Job::Copy(s, _) | Job::Replace(s) => s,
        }
    }
}

enum Done {
    Written {
        new: u64,
        overwrote: bool,
    },
    /// Not compressed: copied unchanged or left where it is.
    Unchanged {
        reason: String,
        overwrote: bool,
    },
}

/// Checks before a run whether settings and folders fit together.
///
/// `output` is `None` when originals are replaced or only headers are shown.
pub fn check_run(
    source: &Path,
    output: Option<&Path>,
    in_place: bool,
    recursive: bool,
    settings: &Settings,
) -> Outcome<()> {
    if method_from_name(&settings.compression).is_none() {
        return Err(t!(
            "cannot write the method {0}. Only lossless methods are possible: {1}",
            format!("{:?}", settings.compression),
            METHODS.join(", ")
        ));
    }
    if in_place && settings.no_verify {
        return Err(t!(
            "originals are only replaced after a check. --no-verify does not work with --in-place."
        ));
    }
    std::fs::metadata(source)
        .map_err(|e| t!("cannot read the source {0}: {1}", source.display(), e))?;
    output.map_or(Ok(()), |o| files::check_output_folder(source, o, recursive))
}

/// What all files of a run share.
#[derive(Default)]
struct RunState {
    /// Canonical folders of all source files.
    source_folders: HashSet<PathBuf>,
    /// The output files written in this run.
    written: Mutex<files::Written>,
}

impl RunState {
    fn new(jobs: &[Job]) -> Self {
        let folders: HashSet<&Path> = jobs.iter().filter_map(|j| j.source().parent()).collect();
        Self {
            source_folders: folders
                .into_iter()
                .filter_map(|f| f.canonicalize().ok())
                .collect(),
            ..Default::default()
        }
    }
}

/// Moves the finished temporary file into place. Returns whether it overwrote a file in
/// the output folder.
///
/// A tiny gap remains between the last look at the source and the rename. Without file
/// locks it cannot be closed.
fn put_in_place(
    temp: TempFile,
    source: &Path,
    output: Option<&Path>,
    state: SourceState,
    run: &RunState,
) -> Outcome<bool> {
    if !state.still_holds(source) {
        return Err(t!(
            "the source changed while it was being processed - left alone"
        ));
    }
    // On Windows the open handle would block the replacement.
    drop(state);
    let failed = |e: std::io::Error| t!("could not rename the file: {0}", e);
    let Some(output) = output else {
        files::copy_permissions(source, &temp.path);
        temp.move_to(source).map_err(failed)?;
        files::sync_folder_of(source);
        return Ok(false);
    };

    let existed;
    {
        // On some file systems `a.exr` and `a.EXR` are one file. The second must not
        // overwrite the first.
        let mut written = run.written.lock().unwrap_or_else(|e| e.into_inner());
        existed = std::fs::symlink_metadata(output).is_ok();
        if written.would_be_hit(output) {
            return Err(t!(
                "another source file has the same output name - not written"
            ));
        }
        temp.move_to(output).map_err(failed)?;
        written.add(output);
    }
    files::sync_folder_of(output);
    Ok(existed)
}

/// Creates the folder of an output file and checks that writing there cannot hit the
/// source.
fn prepare_output(source: &Path, output: &Path, run: &RunState) -> Outcome<()> {
    if let Some(folder) = output.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|e| t!("could not create the output folder: {0}", e))?;
    }
    files::check_output_file(source, output, &run.source_folders)
}

/// Copies a file unchanged and compares the copy with the source.
fn copy_unchanged(
    source: &Path,
    output: &Path,
    reason: &str,
    settings: &Settings,
    run: &RunState,
) -> Outcome<Done> {
    let failed = |e: std::io::Error| t!("could not copy the file: {0}", e);
    let state = SourceState::of(source).map_err(|e| t!("cannot read the file: {0}", e))?;
    prepare_output(source, output, run)?;
    let mut temp = TempFile::next_to(output).map_err(failed)?;
    if let Some(file) = temp.file.as_mut() {
        files::copy_contents(source, file).map_err(failed)?;
    }
    temp.finish(None).map_err(failed)?;
    if !settings.no_verify && !files::same_contents(source, &temp.path).map_err(failed)? {
        return Err(t!("the copy differs from the source - discarded"));
    }
    if let Ok(metadata) = std::fs::metadata(source) {
        let _ = std::fs::set_permissions(&temp.path, metadata.permissions());
    }
    let overwrote = put_in_place(temp, source, Some(output), state, run)?;
    let reason = format!("{reason}{}", t!("copied unchanged"));
    Ok(Done::Unchanged { reason, overwrote })
}

/// Compresses one EXR. Without `output` it replaces the original.
fn compress(
    source: &Path,
    output: Option<&Path>,
    settings: &Settings,
    run: &RunState,
) -> Outcome<Done> {
    let method = method_from_name(&settings.compression).ok_or_else(|| {
        t!(
            "cannot write the method {0}",
            format!("{:?}", settings.compression)
        )
    })?;
    if output.is_none() && settings.no_verify {
        return Err(t!("originals are only replaced after a check"));
    }
    let state = SourceState::of(source).map_err(|e| t!("cannot read the file: {0}", e))?;

    // The output folder must be complete. Leaving out a file that is already
    // compressed, deep or broken would leave a gap there. When replacing, the file
    // already is where it belongs.
    let leave_alone = |reason: String| match output {
        Some(output) => copy_unchanged(source, output, &format!("{reason} - "), settings, run),
        None => Ok(Done::Unchanged {
            reason: format!("{reason} - {}", t!("nothing to do")),
            overwrote: false,
        }),
    };
    // A disk that fails to read is not the same as a broken file. It counts as an
    // error.
    let unreadable = |e: exr::error::Error| match e {
        exr::error::Error::Io(e) => Err(t!("cannot read the file: {0}", e)),
        e => leave_alone(t!("cannot be read as EXR ({0})", e)),
    };

    let meta = match MetaData::read_from_file(source, false) {
        Ok(meta) => meta,
        Err(e) => return unreadable(e),
    };
    let differing = differing_shared_attributes(&meta);
    if !differing.is_empty() {
        return leave_alone(t!(
            "the parts have different values for {0}, which rewriting would lose",
            differing.join(", ")
        ));
    }
    let mut image: AnyImage = match read_all_data_from_file(source) {
        Ok(image) => image,
        Err(e) => return unreadable(e),
    };
    if !settings.force
        && image
            .layer_data
            .iter()
            .all(|l| l.encoding.compression == method)
    {
        return leave_alone(t!("already uses {0}", settings.compression));
    }

    // Writing does not change the pixels, so the image also serves as the reference for
    // the check below.
    for layer in &mut image.layer_data {
        layer.encoding.compression = method;
    }
    if let Some(output) = output {
        prepare_output(source, output, run)?;
    }
    let failed = |e: std::io::Error| t!("could not write the file: {0}", e);
    let mut temp = TempFile::next_to(output.unwrap_or(source)).map_err(failed)?;
    write_exr(&image, &temp, settings.sequential)
        .map_err(|e| t!("could not write the file: {0}", e))?;
    let modified = match output {
        Some(_) => None,
        None => std::fs::metadata(source).and_then(|m| m.modified()).ok(),
    };
    temp.finish(modified).map_err(failed)?;

    if !settings.no_verify {
        let written: AnyImage = read_all_data_from_file(&temp.path)
            .map_err(|e| t!("could not read the output again: {0}", e))?;
        compare_images(&image, &written)?;
        header_bytes::compare(source, &temp.path)?;
    }
    let new = std::fs::metadata(&temp.path).map_err(failed)?.len();
    let overwrote = put_in_place(temp, source, output, state, run)?;
    Ok(Done::Written { new, overwrote })
}

/// Writes into the file that was created exclusively before.
///
/// `to_file` of the exr crate would open it again by its path. The buffer is flushed
/// here because dropping it would hide a write error.
fn write_exr(image: &AnyImage, temp: &TempFile, all_cores: bool) -> exr::error::UnitResult {
    use std::io::Write;
    let file = temp
        .file
        .as_ref()
        .expect("the temporary file is still open");
    let mut buffer = std::io::BufWriter::new(file);
    if all_cores {
        image.write().to_buffered(&mut buffer)?;
    } else {
        image.write().non_parallel().to_buffered(&mut buffer)?;
    }
    buffer.flush()?;
    Ok(())
}

fn process(job: &Job, settings: &Settings, run: &RunState) -> Outcome<Done> {
    let result = catch_unwind(AssertUnwindSafe(|| match job {
        Job::Compress(source, output) => compress(source, Some(output), settings, run),
        Job::Replace(source) => compress(source, None, settings, run),
        Job::Copy(source, output) => copy_unchanged(source, output, "", settings, run),
    }));
    // A broken file can make the library panic. The run goes on.
    result.unwrap_or_else(|_| Err(t!("the program crashed on this file")))
}

// ---------------------------------------------------------------- the whole run

/// Output path of a file, with the same subfolders as in the source.
fn output_path(file: &Path, source: &Path, output: &Path) -> PathBuf {
    // For a single file nothing remains after removing the source path.
    match file.strip_prefix(source) {
        Ok(relative) if !relative.as_os_str().is_empty() => output.join(relative),
        _ => output.join(file.file_name().unwrap_or_default()),
    }
}

/// Builds the list of jobs. Without `output` the originals are replaced, and all other
/// files already are where they belong.
pub fn build_jobs(
    findings: &Findings,
    source: &Path,
    output: Option<&Path>,
    extras: bool,
) -> Vec<Job> {
    let mut jobs = Vec::new();
    for s in &findings.sequences {
        for file in &s.files {
            jobs.push(match output {
                None => Job::Replace(file.clone()),
                Some(o) if s.header.deep => Job::Copy(file.clone(), output_path(file, source, o)),
                Some(o) => Job::Compress(file.clone(), output_path(file, source, o)),
            });
        }
    }
    if let (Some(o), true) = (output, extras) {
        jobs.extend(
            findings
                .extras
                .iter()
                .map(|(file, _)| Job::Copy(file.clone(), output_path(file, source, o))),
        );
    }
    jobs
}

#[derive(Default, Clone)]
pub struct Summary {
    pub written: usize,
    pub unchanged: usize,
    pub failed: usize,
    /// Files in the output folder that existed before and were overwritten.
    pub overwritten: usize,
    pub read_errors: usize,
    /// Size of the compressed files before and after.
    pub old_bytes: u64,
    pub new_bytes: u64,
    /// Size of all processed files, for the throughput.
    pub read_bytes: u64,
    pub cancelled: bool,
    pub seconds: f64,
}

impl Summary {
    pub fn has_errors(&self) -> bool {
        self.failed > 0 || self.read_errors > 0
    }

    pub fn throughput(&self) -> String {
        if self.seconds > 0.0 {
            format!(
                "{}/s",
                size_text((self.read_bytes as f64 / self.seconds) as u64)
            )
        } else {
            "-".into()
        }
    }

    /// Warns when the result does not cover the whole source.
    fn incomplete(&self, skipped: usize, has_output: bool) -> Option<String> {
        let mut reasons = Vec::new();
        if self.read_errors > 0 {
            reasons.push(count(self.read_errors, "read error"));
        }
        if skipped > 0 {
            reasons.push(t!("symlinks or special files left out: {0}", skipped));
        }
        if self.failed > 0 {
            reasons.push(t!("{0} failed", count(self.failed, "file")));
        }
        if self.cancelled {
            reasons.push(t!("cancelled"));
        }
        if reasons.is_empty() {
            return None;
        }
        let reasons = reasons.join(", ");
        Some(if has_output {
            t!("WARNING: the output folder is INCOMPLETE: {0}", reasons)
        } else {
            t!("WARNING: the run is INCOMPLETE: {0}", reasons)
        })
    }
}

/// Runs all jobs and reports every line through `on_line(text, done, total)`.
pub fn run(
    jobs: &[Job],
    findings: &Findings,
    settings: &Settings,
    threads: usize,
    on_line: &(dyn Fn(String, usize, usize) + Sync),
    cancel: &AtomicBool,
) -> Summary {
    let total = jobs.len();
    let done = AtomicUsize::new(0);
    let [written, unchanged, failed, overwritten] = [const { AtomicUsize::new(0) }; 4];
    let [old_bytes, new_bytes, read_bytes] = [const { AtomicU64::new(0) }; 3];
    let state = RunState::new(jobs);
    let start = Instant::now();

    let work = |job: &Job| {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let old = std::fs::metadata(job.source()).map_or(0, |m| m.len());
        let result = process(job, settings, &state);
        read_bytes.fetch_add(old, Ordering::Relaxed);
        let mut overwrote_file = false;
        let text = match result {
            Ok(Done::Written { new, overwrote }) => {
                written.fetch_add(1, Ordering::Relaxed);
                old_bytes.fetch_add(old, Ordering::Relaxed);
                new_bytes.fetch_add(new, Ordering::Relaxed);
                overwrote_file = overwrote;
                let percent = 100.0 * new as f64 / old.max(1) as f64;
                let (old, new) = (size_text(old), size_text(new));
                t!(
                    "OK     {0}  {1} -> {2}  ({3}%)",
                    file_name(job.source()),
                    old,
                    new,
                    format!("{percent:.0}")
                )
            }
            Ok(Done::Unchanged { reason, overwrote }) => {
                unchanged.fetch_add(1, Ordering::Relaxed);
                overwrote_file = overwrote;
                // "SKIP" would sound as if the file were missing in the output folder.
                if matches!(job, Job::Replace(_)) {
                    t!("SKIP   {0}  {1}", file_name(job.source()), reason)
                } else {
                    t!("COPY   {0}  {1}", file_name(job.source()), reason)
                }
            }
            Err(reason) => {
                failed.fetch_add(1, Ordering::Relaxed);
                t!("ERROR  {0}  {1}", file_name(job.source()), reason)
            }
        };
        let note = if overwrote_file {
            overwritten.fetch_add(1, Ordering::Relaxed);
            format!("  {}", t!("(overwrote an existing file)"))
        } else {
            String::new()
        };
        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
        on_line(format!("[{n}/{total}] {text}{note}"), n, total);
    };

    if settings.sequential {
        jobs.iter().for_each(work);
    } else {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .build()
            .expect("could not start the worker threads")
            .install(|| jobs.par_iter().for_each(work));
    }

    let summary = Summary {
        written: written.into_inner(),
        unchanged: unchanged.into_inner(),
        failed: failed.into_inner(),
        overwritten: overwritten.into_inner(),
        read_errors: findings.read_errors.len(),
        old_bytes: old_bytes.into_inner(),
        new_bytes: new_bytes.into_inner(),
        read_bytes: read_bytes.into_inner(),
        cancelled: cancel.load(Ordering::Relaxed),
        seconds: start.elapsed().as_secs_f64(),
    };
    let has_output = jobs.iter().any(|j| !matches!(j, Job::Replace(_)));
    for line in summary_lines(&summary, total, findings.skipped.len(), has_output) {
        on_line(line, done.load(Ordering::Relaxed), total);
    }
    summary
}

fn summary_lines(s: &Summary, total: usize, skipped: usize, has_output: bool) -> Vec<String> {
    let mut lines = vec![
        String::new(),
        "-".repeat(60),
        t!(
            "done: {0} compressed, {1} unchanged, {2} failed",
            s.written,
            s.unchanged,
            s.failed
        ),
        t!(
            "time: {0}   throughput: {1}   ({2})",
            duration_text(s.seconds),
            s.throughput(),
            count(total, "file")
        ),
    ];
    if s.written > 0 {
        let saved = s.old_bytes as i128 - s.new_bytes as i128;
        let (before, after) = (size_text(s.old_bytes), size_text(s.new_bytes));
        let change = size_text(saved.unsigned_abs() as u64);
        let percent = 100.0 * saved.unsigned_abs() as f64 / s.old_bytes.max(1) as f64;
        let percent = format!("{percent:.1}");
        lines.push(if saved < 0 {
            t!(
                "before: {0}   after: {1}   grown by: {2} ({3}%)",
                before,
                after,
                change,
                percent
            )
        } else {
            t!(
                "before: {0}   after: {1}   saved: {2} ({3}%)",
                before,
                after,
                change,
                percent
            )
        });
    }
    if s.overwritten > 0 {
        lines.push(t!(
            "overwrote {0} in the output folder",
            count(s.overwritten, "existing file")
        ));
    }
    lines.extend(s.incomplete(skipped, has_output));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small_exr(folder: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(folder).unwrap();
        let path = folder.join(name);
        write_rgba_file(&path, 4, 4, |_, _| (0.5_f32, 0.5_f32, 0.5_f32, 1.0_f32)).unwrap();
        path
    }

    fn fresh_folder(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("oec_engine_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn settings() -> Settings {
        Settings {
            compression: "zip".into(),
            force: false,
            sequential: false,
            no_verify: false,
        }
    }

    #[test]
    fn groups_sequences_and_extras() {
        let folder = fresh_folder("find");
        for name in [
            "beauty.0001.exr",
            "beauty.0002.exr",
            "beauty.0004.exr",
            "crypto.0001.exr",
        ] {
            small_exr(&folder, name);
        }
        small_exr(&folder.join("sub"), "beauty.0001.exr");
        std::fs::write(folder.join("slate.PNG"), b"not an exr").unwrap();
        std::fs::write(folder.join("note.txt"), b"neither").unwrap();

        let f = find(&folder, true);
        assert_eq!(f.sequences.len(), 3, "beauty, crypto, sub/beauty");
        assert_eq!(f.extras.len(), 2);
        let beauty = &f.sequences[0];
        assert_eq!(beauty.pattern, "beauty.####.exr");
        assert_eq!(beauty.files.len(), 3);
        assert_eq!(beauty.range, Some((1, 4)));
        assert_eq!(beauty.missing, vec![3]);
        assert_eq!((beauty.header.width, beauty.header.channels), (4, 4));
        assert_eq!(f.sequences[2].folder, Path::new("sub"));

        assert_eq!(find(&folder, false).sequences.len(), 2);
        let single = find(&folder.join("beauty.0002.exr"), true);
        assert_eq!(single.sequences.len(), 1);
        assert_eq!(single.sequences[0].range, Some((2, 2)));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn builds_jobs() {
        let mut deep = Sequence {
            pattern: "vol.####.exr".into(),
            folder: PathBuf::new(),
            files: vec![PathBuf::from("src/vol.0001.exr")],
            range: Some((1, 1)),
            missing: Vec::new(),
            bytes: 0,
            outliers: 0,
            header: HeaderInfo::default(),
        };
        let flat = deep.clone();
        deep.header.deep = true;
        let f = Findings {
            sequences: vec![deep, flat],
            extras: vec![(PathBuf::from("/somewhere/else/slate.png"), 10)],
            ..Default::default()
        };
        let (source, output) = (Path::new("src"), Path::new("out"));

        let jobs = build_jobs(&f, source, Some(output), true);
        assert!(matches!(&jobs[0], Job::Copy(_, o) if *o == output.join("vol.0001.exr")));
        assert!(matches!(&jobs[1], Job::Compress(..)));
        assert!(matches!(&jobs[2], Job::Copy(_, o) if o.starts_with(output)));
        assert_eq!(build_jobs(&f, source, Some(output), false).len(), 2);
        let jobs = build_jobs(&f, source, None, true);
        assert!(jobs.len() == 2 && jobs.iter().all(|j| matches!(j, Job::Replace(_))));
    }

    #[test]
    fn describes_files() {
        let folder = fresh_folder("describe");
        let text = describe(&small_exr(&folder, "a.0001.exr")).join("\n");
        for expected in ["a.0001.exr", "4x4", "channels: 4", "compression: rle"] {
            assert!(text.contains(expected), "{expected} missing: {text}");
        }
        std::fs::write(folder.join("broken.exr"), b"no").unwrap();
        assert!(describe(&folder.join("broken.exr"))[1].contains("cannot read"));
        assert!(!read_header(&folder.join("broken.exr")).readable);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn writes_only_lossless_methods() {
        for name in METHODS {
            assert_eq!(method_name(method_from_name(name).unwrap()), name);
            assert!(!method_description(name).is_empty());
        }
        for name in ["pxr24", "b44", "b44a", "dwaa", "dwab", "nonsense"] {
            assert!(method_from_name(name).is_none(), "{name}");
        }
        assert_eq!(method_name(Compression::DWAA(None)), "dwaa");
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "needs the share \\\\localhost\\C$, see the workflow"]
    fn recognises_a_real_network_drive() {
        assert!(is_network_path(Path::new(r"\\localhost\C$\Windows")));
        assert!(!is_network_path(Path::new(r"C:\Windows")));
    }

    #[test]
    fn recognises_network_paths() {
        assert!(is_unc(r"\\?\UNC\server\share\x"));
        assert!(is_unc(r"\\server\share\x"));
        assert!(!is_unc(r"\\?\C:\x"));
        assert!(!is_unc(r"\\.\COM1"));
        assert!(!is_unc("/Volumes/share"));
    }

    #[test]
    fn formats_numbers() {
        assert_eq!(size_text(1023), "1023 B");
        assert_eq!(size_text(1536), "1.5 KB");
        assert_eq!(size_text(3 << 40), "3.0 TB");
        assert_eq!(size_text(5000 << 40), "5000.0 TB");
        assert_eq!(duration_text(59.94), "59.9 s");
        assert_eq!(duration_text(61.0), "1:01 min");
        assert_eq!(duration_text(3661.0), "1:01:01 h");
    }

    #[test]
    fn a_source_changed_during_the_run_is_not_replaced() {
        let folder = fresh_folder("changed");
        let path = small_exr(&folder, "a.0001.exr");
        let state = SourceState::of(&path).unwrap();
        let mut temp = TempFile::next_to(&path).unwrap();
        temp.finish(None).unwrap();

        // Somebody renders the file again while the old version is being compressed.
        std::fs::write(&path, b"new version").unwrap();
        assert!(put_in_place(temp, &path, None, state, &RunState::default()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"new version");
        assert_eq!(
            std::fs::read_dir(&folder).unwrap().count(),
            1,
            "temporary file left"
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn names_that_differ_only_in_case_do_not_overwrite_each_other() {
        let folder = fresh_folder("case");
        let output = folder.join("out");
        let jobs = [
            Job::Compress(
                small_exr(&folder.join("one"), "a.exr"),
                output.join("a.exr"),
            ),
            Job::Compress(
                small_exr(&folder.join("two"), "a.EXR"),
                output.join("a.EXR"),
            ),
        ];
        let findings = Findings::default();
        let s = run(
            &jobs,
            &findings,
            &settings(),
            2,
            &|_, _, _| {},
            &AtomicBool::new(false),
        );
        // One or two files, depending on the file system. A frame must never disappear
        // silently.
        assert_eq!(s.written, std::fs::read_dir(&output).unwrap().count());
        assert_eq!(s.written + s.failed, 2);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_output_folder_does_not_hide_a_written_file() {
        let folder = fresh_folder("hidden");
        let output = folder.join("out");
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(folder.join("other"), b"x").unwrap();
        std::os::unix::fs::symlink(folder.join("other"), output.join("a.exr")).unwrap();
        let jobs = [("one", "a.exr"), ("two", "a.EXR")].map(|(from, name)| {
            Job::Compress(small_exr(&folder.join(from), name), output.join(name))
        });
        let quiet = |_: String, _: usize, _: usize| {};
        let s = run(
            &jobs,
            &Findings::default(),
            &settings(),
            1,
            &quiet,
            &AtomicBool::new(false),
        );
        assert_eq!(s.written, std::fs::read_dir(&output).unwrap().count());
        assert_eq!(s.written + s.failed, 2);
        assert_eq!(std::fs::read(folder.join("other")).unwrap(), b"x");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn replacing_needs_the_check_in_the_engine_too() {
        let folder = fresh_folder("no_verify");
        let path = small_exr(&folder, "a.0001.exr");
        let before = std::fs::read(&path).unwrap();
        let s = Settings {
            no_verify: true,
            ..settings()
        };
        assert!(compress(&path, None, &s, &RunState::default()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_check_finds_a_single_flipped_bit() {
        let image = |value: f32, name: &str| -> AnyImage {
            let samples = Levels::Singular(FlatSamples::F32(vec![0.0, 1.0, f32::NAN, value]));
            let channels =
                AnyChannels::sort([AnyChannel::new(name, samples)].into_iter().collect());
            Image::from_layers(
                ImageAttributes::with_size((2, 2)),
                Layers::from_iter([Layer::new(
                    (2, 2),
                    LayerAttributes::named("a"),
                    Encoding::UNCOMPRESSED,
                    channels,
                )]),
            )
        };
        assert!(
            compare_images(&image(0.0, "Z"), &image(0.0, "Z")).is_ok(),
            "NaN"
        );
        assert!(
            compare_images(&image(0.0, "Z"), &image(-0.0, "Z")).is_err(),
            "-0.0"
        );
        assert!(
            compare_images(&image(0.0, "Z"), &image(0.0, "z")).is_err(),
            "name"
        );
    }
}
