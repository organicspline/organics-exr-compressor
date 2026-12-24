//! Helpers for the integration tests. They run the finished program, so the whole way
//! from the arguments to the file on disk is covered.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use exr::image::write::layers::{LayersWriter, WritableLayers};
use exr::prelude::*;

pub type AnyImage = Image<Layers<AnyChannels<Levels<FlatSamples>>>>;

/// Empty folder that is removed at the end of a passed test.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("oec_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Self(p.canonicalize().unwrap())
    }
}

impl std::ops::Deref for Folder {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

/// Runs the program and returns the exit code and everything it printed.
pub fn run(args: &[&dyn AsRef<std::ffi::OsStr>]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_organics-exr-compressor"))
        .args(args)
        .output()
        .unwrap();
    let text = [output.stdout, output.stderr].concat();
    let text = String::from_utf8_lossy(&text).into_owned();
    (output.status.code().unwrap_or(-1), text)
}

/// A folder with one uncompressed frame and one that already uses zip.
pub fn source_with_two_frames(base: &Path) -> (PathBuf, Vec<Snapshot>) {
    let source = base.join("source");
    let (a, b) = (source.join("a.0001.exr"), source.join("b.0001.exr"));
    write_simple(&a, Compression::Uncompressed);
    write_simple(&b, Compression::ZIP16);
    (source, vec![Snapshot::of(&a), Snapshot::of(&b)])
}

pub fn write_simple(path: &Path, compression: Compression) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let encoding = Encoding {
        compression,
        ..Encoding::UNCOMPRESSED
    };
    let channels = SpecificChannels::rgba(|Vec2(x, y)| (x as f32, y as f32, 0.5_f32, 1.0_f32));
    let layer = Layer::new((32, 32), LayerAttributes::named("rgba"), encoding, channels);
    Image::from_layer(layer).write().to_file(path).unwrap();
}

/// The bytes of a file at one moment.
pub struct Snapshot {
    path: PathBuf,
    bytes: Vec<u8>,
}

impl Snapshot {
    pub fn of(path: &Path) -> Self {
        Self {
            path: path.into(),
            bytes: fs::read(path).unwrap(),
        }
    }

    pub fn assert_unchanged(&self) {
        self.assert_same_as(&self.path);
    }

    pub fn assert_same_as(&self, other: &Path) {
        assert!(
            fs::read(other).unwrap() == self.bytes,
            "changed: {}",
            other.display()
        );
    }
}

pub fn assert_unchanged(snapshots: &[Snapshot]) {
    snapshots.iter().for_each(Snapshot::assert_unchanged);
}

pub fn read_exr(path: &Path) -> AnyImage {
    read_all_data_from_file(path).unwrap()
}

pub fn header(path: &Path) -> exr::meta::Headers {
    exr::meta::MetaData::read_from_file(path, false)
        .unwrap()
        .headers
}

/// Bit patterns of all samples: per part, per channel, per resolution level.
pub fn bits(image: &AnyImage) -> Vec<(String, Vec<Vec<u32>>)> {
    let level = |samples: &FlatSamples| match samples {
        FlatSamples::F16(v) => v.iter().map(|x| u32::from(x.to_bits())).collect(),
        FlatSamples::F32(v) => v.iter().map(|x| x.to_bits()).collect(),
        FlatSamples::U32(v) => v.clone(),
    };
    let mut all = Vec::new();
    for (i, part) in image.layer_data.iter().enumerate() {
        for c in &part.channel_data.list {
            let levels = c.sample_data.levels_as_slice().iter().map(level).collect();
            all.push((format!("{i}/{}", c.name), levels));
        }
    }
    all
}

/// Writes an image after changing its headers by hand. The usual way of the exr crate
/// cannot write parts that disagree on shared attributes.
pub fn write_with_headers<L>(
    path: &Path,
    image: &Image<L>,
    change: impl FnOnce(&mut exr::meta::Headers),
) where
    L: for<'a> WritableLayers<'a>,
{
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut headers = image.layer_data.infer_headers(&image.attributes);
    let layers = image.layer_data.create_writer(&headers);
    change(&mut headers);
    let file = std::io::BufWriter::new(fs::File::create(path).unwrap());
    exr::block::write(file, headers, false, |meta, writer| {
        use exr::block::writer::ChunksWriter;
        let blocks = meta
            .collect_ordered_block_data(|b| layers.extract_uncompressed_block(&meta.headers, b));
        for (i, block) in blocks {
            writer.write_chunk(i, block.compress_to_chunk(&meta.headers)?)?;
        }
        Ok(())
    })
    .unwrap();
}
