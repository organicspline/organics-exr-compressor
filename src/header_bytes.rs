//! Compares header attributes as raw bytes, without the exr crate.
//!
//! The crate adjusts some values while reading, for example a box with swapped
//! corners. Reading both files with it would then show no difference although an
//! attribute changed. Only the bytes count here.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;

struct Attribute {
    name: Vec<u8>,
    kind: Vec<u8>,
    value: Vec<u8>,
}

fn read_text(r: &mut impl BufRead) -> io::Result<Vec<u8>> {
    let mut text = Vec::new();
    r.take(1024).read_until(0, &mut text)?;
    if text.pop() != Some(0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the header ends in the middle of a name",
        ));
    }
    Ok(text)
}

fn read_u32(r: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0u8; 4];
    r.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

/// All attributes, one list per part.
fn read_parts(path: &Path) -> io::Result<Vec<Vec<Attribute>>> {
    let mut r = BufReader::new(File::open(path)?);
    read_u32(&mut r)?; // magic number, already checked by the exr crate
    let multipart = read_u32(&mut r)? & (1 << 12) != 0;
    let mut parts = Vec::new();
    loop {
        let mut part = Vec::new();
        loop {
            let name = read_text(&mut r)?;
            if name.is_empty() {
                break;
            }
            let kind = read_text(&mut r)?;
            let size = u64::from(read_u32(&mut r)?);
            let mut value = Vec::new();
            if (&mut r).take(size).read_to_end(&mut value)? as u64 != size {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            part.push(Attribute { name, kind, value });
        }
        // In a multipart file an empty header ends the list.
        if part.is_empty() {
            break;
        }
        parts.push(part);
        if !multipart {
            break;
        }
    }
    Ok(parts)
}

/// Checks that every attribute of the original is unchanged in the output.
///
/// Attributes that belong to the compression method are left out. The output may have
/// more attributes: the exr crate adds `chunkCount`, for example.
pub fn compare(original: &Path, output: &Path) -> Result<(), String> {
    let read = |p| read_parts(p).map_err(|e| format!("could not compare the headers: {e}"));
    let (a, b) = (read(original)?, read(output)?);
    if a.len() != b.len() {
        return Err(format!(
            "number of parts differs ({} -> {})",
            a.len(),
            b.len()
        ));
    }
    for (i, (part, written)) in a.iter().zip(&b).enumerate() {
        for x in part {
            if [&b"compression"[..], b"chunkCount", b"dwaCompressionLevel"].contains(&&x.name[..]) {
                continue;
            }
            let found = written.iter().any(|y| {
                x.name == y.name && x.kind == y.kind && same_value(&x.name, &x.value, &y.value)
            });
            if !found {
                return Err(format!(
                    "part {i}: attribute {} would not stay unchanged",
                    String::from_utf8_lossy(&x.name)
                ));
            }
        }
    }
    Ok(())
}

fn same_value(name: &[u8], a: &[u8], b: &[u8]) -> bool {
    // The upper four bits of the tile mode say how level sizes are rounded. With a
    // single level they mean nothing, and the exr crate always writes "round down".
    let one_level = |v: &[u8]| v.len() == 9 && v[8] & 15 == 0;
    a == b || (name == b"tiles" && one_level(a) && one_level(b) && a[..8] == b[..8])
}
