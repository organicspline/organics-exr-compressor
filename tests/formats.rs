//! Tests that everything inside an EXR survives.

mod common;

use std::fs;
use std::path::Path;

use common::*;
use exr::image::RipMaps;
use exr::math::RoundingMode;
use exr::meta::attribute::{EnvironmentMap, TimeCode};
use exr::prelude::*;

const METHODS: [&str; 5] = ["none", "rle", "zips", "zip", "piz"];

fn f16s(n: usize) -> FlatSamples {
    FlatSamples::F16((0..n).map(|i| f16::from_f32(i as f32 * 0.37)).collect())
}

fn f32s(n: usize) -> FlatSamples {
    FlatSamples::F32((0..n).map(|i| (i as f32).sin()).collect())
}

fn part(
    name: &str,
    size: usize,
    encoding: Encoding,
    channels: Vec<AnyChannel<FlatSamples>>,
) -> Layer<AnyChannels<FlatSamples>> {
    let channels = AnyChannels::sort(channels.into_iter().collect());
    Layer::new(
        (size, size),
        LayerAttributes::named(name),
        encoding,
        channels,
    )
}

fn image_of<L>(size: usize, layers: L) -> Image<L> {
    let window = IntegerBounds::from_dimensions((size, size));
    Image {
        attributes: ImageAttributes::new(window),
        layer_data: layers,
    }
}

fn position(bytes: &[u8], search: &[u8]) -> usize {
    let mut windows = bytes.windows(search.len());
    windows
        .position(|w| w == search)
        .expect("the test file contains these bytes")
}

/// Compresses `file` with every method and compares the result with the original.
fn assert_survives(base: &Path, file: &Path) {
    let before = read_exr(file);
    let original = Snapshot::of(file);
    for method in METHODS {
        let output = base.join("output").join(method);
        let (code, text) = run(&[&file, &"-o", &output, &"-z", &method, &"--force"]);
        assert_eq!(code, 0, "{method}: {text}");
        assert!(text.contains("] OK"), "{method}: {text}");
        let written = output.join(file.file_name().unwrap());
        let after = read_exr(&written);
        assert!(bits(&before) == bits(&after), "{method}: pixels differ");
        assert_eq!(before.attributes, after.attributes, "{method}");
        for (a, b) in header(file).iter().zip(&header(&written)) {
            assert_eq!(a.own_attributes, b.own_attributes, "{method}");
            assert_eq!(a.channels, b.channels, "{method}");
            assert_eq!(
                (a.blocks, a.line_order),
                (b.blocks, b.line_order),
                "{method}"
            );
        }
    }
    original.assert_unchanged();
}

#[test]
fn mixed_bit_depths_and_cryptomatte() {
    let base = Folder::new("cryptomatte");
    let file = base.join("render.0001.exr");
    let n = 48 * 48;
    let mut channels = vec![
        AnyChannel::new("R", f16s(n)),
        AnyChannel::new("depth.Z", f32s(n)),
        AnyChannel::new(
            "objectId",
            FlatSamples::U32((0..n as u32).map(|i| i << 20).collect()),
        ),
    ];
    for c in ["r", "g", "b", "a"] {
        channels.push(AnyChannel::new(
            format!("CryptoObject00.{c}").as_str(),
            f32s(n),
        ));
    }
    let mut layer = part("rgba", 48, Encoding::UNCOMPRESSED, channels);
    let manifest = r#"{"ball":"8e2b2a51","floor":"1f3c9d02","Größe":"00000001"}"#;
    for (key, value) in [
        ("cryptomatte/d593dd7/name", "CryptoObject"),
        ("cryptomatte/d593dd7/hash", "MurmurHash3_32"),
        ("cryptomatte/d593dd7/conversion", "uint32_to_float32"),
        ("cryptomatte/d593dd7/manifest", manifest),
    ] {
        let value = Text::from_bytes_unchecked(value.as_bytes().into());
        layer
            .attributes
            .other
            .insert(Text::from(key), AttributeValue::Text(value));
    }
    image_of(48, layer).write().to_file(&file).unwrap();
    assert_survives(&base, &file);

    let bytes = fs::read(base.join("output/zip/render.0001.exr")).unwrap();
    let found = bytes
        .windows(manifest.len())
        .any(|w| w == manifest.as_bytes());
    assert!(found, "manifest changed");
}

#[test]
fn nan_and_negative_zero() {
    let base = Folder::new("nan");
    let file = base.join("depth.0001.exr");
    let mut depth = vec![f32::NAN; 64];
    depth[3] = f32::from_bits(0x7fc0_1234); // NaN with a payload
    depth[4] = f32::INFINITY;
    let mut zeros = vec![0.0_f32; 64];
    zeros[0] = -0.0;
    let half = vec![f16::from_bits(0x7e01); 64];
    let channels = vec![
        AnyChannel::new("Z", FlatSamples::F32(depth)),
        AnyChannel::new("flag.X", FlatSamples::F32(zeros)),
        AnyChannel::new("half.X", FlatSamples::F16(half)),
    ];
    image_of(8, part("rgba", 8, Encoding::UNCOMPRESSED, channels))
        .write()
        .to_file(&file)
        .unwrap();
    assert_survives(&base, &file);
}

#[test]
fn multipart() {
    let base = Folder::new("multipart");
    let file = base.join("parts.0001.exr");
    let e = Encoding::UNCOMPRESSED;
    let mut beauty = part("beauty", 16, e, vec![AnyChannel::new("R", f16s(256))]);
    beauty.attributes.comments = Some("only on this part".into());
    // Smaller than the image and moved.
    let mut crop = part("crop", 8, e, vec![AnyChannel::new("Z", f32s(64))]);
    crop.attributes.layer_position = Vec2(-3, 5);
    let mut image = image_of(16, Layers::from(vec![beauty, crop]));
    image.attributes.pixel_aspect = 1.5;
    image.attributes.time_code = Some(TimeCode {
        hours: 1,
        ..Default::default()
    });
    image.write().to_file(&file).unwrap();
    assert_survives(&base, &file);
}

#[test]
fn parts_with_different_shared_attributes_are_not_rewritten() {
    let base = Folder::new("shared");
    let source = base.join("source");
    let make = |name: &str| {
        part(
            name,
            8,
            Encoding::UNCOMPRESSED,
            vec![AnyChannel::new("Z", f32s(64))],
        )
    };
    let image = image_of(8, Layers::from(vec![make("left"), make("right")]));
    type Change = fn(&mut ImageAttributes);
    let cases: [(&str, Change); 4] = [
        ("displayWindow", |a| a.display_window.size = Vec2(9, 9)),
        ("pixelAspectRatio", |a| a.pixel_aspect = 2.0),
        ("timeCode", |a| a.time_code = Some(TimeCode::default())),
        ("chromaticities", |a| {
            a.chromaticities = Some(exr::meta::attribute::Chromaticities {
                red: Vec2(0.7, 0.3),
                green: Vec2(0.2, 0.7),
                blue: Vec2(0.1, 0.1),
                white: Vec2(0.3, 0.3),
            })
        }),
    ];
    for (name, change) in cases {
        let file = source.join(format!("{name}.exr"));
        write_with_headers(&file, &image, |h| change(&mut h[1].shared_attributes));
        let before = Snapshot::of(&file);

        let (code, text) = run(&[&file, &"--in-place"]);
        before.assert_unchanged();
        assert_eq!(code, 0, "{text}");
        assert!(
            text.contains(&format!("different values for {name},")),
            "{text}"
        );

        let output = base.join("output");
        let (code, text) = run(&[&file, &"-o", &output]);
        assert_eq!(code, 0, "{text}");
        before.assert_same_as(&output.join(format!("{name}.exr")));
    }
}

#[test]
fn tiles_and_resolution_levels() {
    let base = Folder::new("tiles");
    let tiles = Encoding {
        blocks: exr::image::Blocks::Tiles(Vec2(8, 8)),
        line_order: LineOrder::Increasing,
        ..Encoding::UNCOMPRESSED
    };
    let one = base.join("tiled.exr");
    image_of(
        20,
        part("a", 20, tiles, vec![AnyChannel::new("Z", f32s(400))]),
    )
    .write()
    .to_file(&one)
    .unwrap();
    assert_survives(&base, &one);

    let write_levels = |name: &str, levels: Levels<FlatSamples>| {
        let file = base.join(name);
        let channels = AnyChannels::sort([AnyChannel::new("Z", levels)].into_iter().collect());
        let layer = Layer::new((16, 16), LayerAttributes::named("a"), tiles, channels);
        image_of(16, layer).write().to_file(&file).unwrap();
        file
    };
    let sizes = [16, 8, 4, 2, 1];
    let mip = write_levels(
        "mipmap.exr",
        Levels::Mip {
            rounding_mode: RoundingMode::Down,
            level_data: sizes.iter().map(|s| f32s(s * s)).collect(),
        },
    );
    assert_eq!(
        bits(&read_exr(&mip))[0].1.len(),
        5,
        "the test file has no levels"
    );
    assert_survives(&base, &mip);

    let maps = sizes
        .iter()
        .flat_map(|y| sizes.iter().map(move |x| f32s(x * y)));
    let rip = write_levels(
        "ripmap.exr",
        Levels::Rip {
            rounding_mode: RoundingMode::Down,
            level_data: RipMaps {
                map_data: maps.collect(),
                level_count: Vec2(5, 5),
            },
        },
    );
    assert_survives(&base, &rip);
}

#[test]
fn files_the_library_cannot_read_are_left_alone() {
    let base = Folder::new("broken");
    let source = base.join("source");
    let whole = base.join("whole.exr");
    write_simple(&whole, Compression::Uncompressed);
    let bytes = fs::read(&whole).unwrap();
    let deep = {
        let mut b = bytes.clone();
        let old = b"type\0string\0\x0d\0\0\0scanlineimage";
        let start = position(&b, old);
        let new = *b"type\0string\0\x0c\0\0\0deepscanline";
        b.splice(start..start + old.len(), new);
        b[5] |= 0b1000; // the flag for deep data
        b
    };
    let subsampled = {
        let mut b = bytes.clone();
        // Name, bit depth, four bytes, then the sampling in x and y.
        let start = position(&b, b"R\0\x02\0\0\0") + 10;
        assert_eq!(b[start..start + 8], [1, 0, 0, 0, 1, 0, 0, 0]);
        b[start] = 2;
        b[start + 4] = 2;
        b
    };
    fs::create_dir_all(&source).unwrap();
    for (name, content) in [
        ("cut_in_pixels.exr", &bytes[..bytes.len() - 100]),
        ("cut_in_header.exr", &bytes[..60]),
        ("empty.exr", &[][..]),
        ("text.exr", &b"this is not an EXR"[..]),
        ("deep.exr", &deep[..]),
        ("subsampled.exr", &subsampled[..]),
    ] {
        let file = source.join(name);
        fs::write(&file, content).unwrap();
        let before = Snapshot::of(&file);
        let (code, text) = run(&[&file, &"--in-place"]);
        before.assert_unchanged();
        assert_eq!(code, 0, "{name}: {text}");
        assert!(text.contains("SKIP"), "{name}: {text}");
        let (code, text) = run(&[&file, &"-o", &base.join("output")]);
        assert_eq!(code, 0, "{name}: {text}");
        before.assert_same_as(&base.join("output").join(name));
    }
}

/// The exr crate rejects or silently adjusts attributes with unusual values. Neither may
/// end in a replaced original.
#[test]
fn attributes_the_library_does_not_understand_are_not_lost() {
    let base = Folder::new("attributes");
    let cube = AttributeValue::EnvironmentMap(EnvironmentMap::Cube);
    let window = AttributeValue::IntegerBounds(IntegerBounds::from_dimensions((4, 4)));
    let swapped: Vec<u8> = [9i32, 9, 1, 1]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    type Case<'a> = (&'a str, AttributeValue, &'a [u8], Vec<u8>, i32);
    let cases: [Case; 2] = [
        // rejected while reading, so the file is skipped
        ("surround", cube, b"surround\0envmap\0", vec![7], 0),
        // corners get swapped while reading, so the check has to fail
        ("region", window, b"region\0box2i\0", swapped, 1),
    ];
    for (name, value, search, bytes, expected_code) in cases {
        let file = base.join(name).join("a.0001.exr");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut layer = part(
            "a",
            8,
            Encoding::UNCOMPRESSED,
            vec![AnyChannel::new("Z", f32s(64))],
        );
        layer.attributes.other.insert(Text::from(name), value);
        image_of(8, layer).write().to_file(&file).unwrap();
        let mut content = fs::read(&file).unwrap();
        let start = position(&content, search);
        let start = start + search.len() + 4;
        content[start..start + bytes.len()].copy_from_slice(&bytes);
        fs::write(&file, &content).unwrap();

        let before = Snapshot::of(&file);
        let (code, text) = run(&[&file, &"--in-place"]);
        before.assert_unchanged();
        assert_eq!(code, expected_code, "{text}");
        assert!(!text.contains("] OK"), "{text}");
    }
}
