//! Writes synthetic, uncompressed 1920x1080 EXR frames for measurements and for
//! `tests/crosscheck.py`:
//!
//!     cargo run --release --example make_test_frames -- FOLDER [FRAMES]
//!
//! Every frame has 22 channels: 13 half channels with smooth gradients, of which three
//! carry grain, and 9 float channels, with NaN in the depth channel. This is not a real
//! render and says nothing about how well one compresses.

use std::path::PathBuf;

use exr::prelude::*;

const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;

/// Small random number generator, so that every run writes the same frames.
fn noise(seed: u64) -> impl FnMut() -> f32 {
    let mut state = seed | 1;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn gradient(frame: usize, channel: usize) -> impl Fn(usize) -> f32 {
    let shift = (frame * 7 + channel * 131) as f32;
    move |i| {
        let (x, y) = ((i % WIDTH) as f32, (i / WIDTH) as f32);
        0.5 + 0.5 * ((x + shift) / 311.0).sin() * (y / 173.0).cos()
    }
}

fn channel(name: &str, frame: usize, index: usize) -> AnyChannel<FlatSamples> {
    let value = gradient(frame, index);
    let samples = 0..WIDTH * HEIGHT;
    let data = if name.starts_with("diffuse") {
        let mut grain = noise((frame * 100 + index + 1) as u64);
        FlatSamples::F16(
            samples
                .map(|i| f16::from_f32(value(i) + 0.02 * grain()))
                .collect(),
        )
    } else if name.contains(['X', 'Y', 'Z']) || name.starts_with("Crypto") {
        let outside = |i: usize| name == "depth.Z" && i / WIDTH < HEIGHT / 4;
        FlatSamples::F32(
            samples
                .map(|i| if outside(i) { f32::NAN } else { value(i) })
                .collect(),
        )
    } else {
        FlatSamples::F16(samples.map(|i| f16::from_f32(value(i))).collect())
    };
    AnyChannel::new(name, data)
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let Some(folder) = args.next().map(PathBuf::from) else {
        eprintln!("usage: make_test_frames FOLDER [FRAMES]");
        std::process::exit(2);
    };
    let frames = match args.next() {
        None => 12,
        Some(n) => n.to_string_lossy().parse().expect("FRAMES is a number"),
    };
    let names = [
        "R",
        "G",
        "B",
        "A",
        "diffuse.R",
        "diffuse.G",
        "diffuse.B",
        "specular.R",
        "specular.G",
        "specular.B",
        "emission.R",
        "emission.G",
        "emission.B",
        "normal.X",
        "normal.Y",
        "normal.Z",
        "motion.X",
        "motion.Y",
        "depth.Z",
        "CryptoObject00.r",
        "CryptoObject00.g",
        "CryptoObject00.b",
    ];
    std::fs::create_dir_all(&folder).expect("the folder can be created");
    for frame in 1..=frames {
        let channels = names
            .iter()
            .enumerate()
            .map(|(i, name)| channel(name, frame, i));
        let mut attributes = LayerAttributes::named("rgba");
        let manifest = AttributeValue::Text(Text::from(r#"{"ball":"8e2b2a51"}"#));
        attributes
            .other
            .insert(Text::from("cryptomatte/d593dd7/manifest"), manifest);
        let layer = Layer::new(
            (WIDTH, HEIGHT),
            attributes,
            Encoding::UNCOMPRESSED,
            AnyChannels::sort(channels.collect()),
        );
        let path = folder.join(format!("synthetic.{frame:04}.exr"));
        Image::from_layer(layer)
            .write()
            .to_file(&path)
            .expect("the frame can be written");
        println!("{}", path.display());
    }
}
