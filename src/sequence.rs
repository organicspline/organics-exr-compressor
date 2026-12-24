//! Splits file names into sequence name and frame number.
//!
//! Text only, no file access. That keeps the grouping testable without any EXR.

use std::collections::HashSet;

/// Parts of a file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameParts {
    pub stem: String,
    pub separator: String,
    pub digits: usize,
    pub frame: Option<u32>,
}

/// The frame number is the last run of digits before the extension.
///
/// In `beauty.v003.0001.exr` the version therefore stays part of the stem. A number
/// that does not fit into 32 bits is an ID, not a frame, and stays there as well.
pub fn split_name(file_name: &str) -> NameParts {
    let base = file_name.rfind('.').map_or(file_name, |i| &file_name[..i]);
    let without_frame = || NameParts {
        stem: base.to_string(),
        separator: String::new(),
        digits: 0,
        frame: None,
    };

    let front = base.trim_end_matches(|c: char| c.is_ascii_digit());
    let Ok(frame) = base[front.len()..].parse::<u32>() else {
        return without_frame();
    };
    let digits = base.len() - front.len();
    let stem = front.strip_suffix(['.', '_', '-']).unwrap_or(front);
    NameParts {
        stem: stem.to_string(),
        separator: front[stem.len()..].to_string(),
        digits,
        frame: Some(frame),
    }
}

/// Display name of the sequence, such as `beauty.####.exr`.
pub fn pattern(parts: &NameParts, file_name: &str) -> String {
    match parts.frame {
        None => file_name.to_string(),
        Some(_) => format!(
            "{}{}{}.exr",
            parts.stem,
            parts.separator,
            "#".repeat(parts.digits)
        ),
    }
}

/// Numbers missing between the first and the last frame.
///
/// Reports nothing for an absurd range. One odd file name would otherwise produce
/// millions of entries.
pub fn missing_frames(frames: &[u32]) -> Vec<u32> {
    let (Some(&first), Some(&last)) = (frames.iter().min(), frames.iter().max()) else {
        return Vec::new();
    };
    if last - first > 1_000_000 {
        return Vec::new();
    }
    let present: HashSet<u32> = frames.iter().copied().collect();
    (first..=last).filter(|n| !present.contains(n)).collect()
}

/// Indices of files larger than four times the median.
///
/// Only the first header of a sequence is read for the listing. A change of structure
/// in the middle would go unnoticed, but it usually shows in the file size.
pub fn size_outliers(sizes: &[u64]) -> Vec<usize> {
    if sizes.len() < 3 {
        return Vec::new();
    }
    let mut sorted = sizes.to_vec();
    sorted.sort_unstable();
    let median = sorted[sorted.len() / 2];
    if median == 0 {
        return Vec::new();
    }
    let limit = median.saturating_mul(4);
    (0..sizes.len()).filter(|&i| sizes[i] > limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, stem: &str, separator: &str, digits: usize, frame: Option<u32>) {
        let expected = NameParts {
            stem: stem.into(),
            separator: separator.into(),
            digits,
            frame,
        };
        assert_eq!(split_name(name), expected, "{name}");
    }

    #[test]
    fn splits_names() {
        check("beauty.0001.exr", "beauty", ".", 4, Some(1));
        check("beauty_0001.exr", "beauty", "_", 4, Some(1));
        check("beauty.v003.0001.exr", "beauty.v003", ".", 4, Some(1));
        check("slate.exr", "slate", "", 0, None);
        check("0001.exr", "", "", 4, Some(1));
        check("frame01.exr", "frame", "", 2, Some(1));
        check("id99999999999.exr", "id99999999999", "", 0, None);
        check("größe-07.exr", "größe", "-", 2, Some(7));
    }

    #[test]
    fn pattern_replaces_digits() {
        let show = |name: &str| pattern(&split_name(name), name);
        assert_eq!(show("beauty.0001.exr"), "beauty.####.exr");
        assert_eq!(show("0001.exr"), "####.exr");
        assert_eq!(show("slate.exr"), "slate.exr");
    }

    #[test]
    fn finds_missing_frames() {
        assert_eq!(missing_frames(&[1, 2, 4, 5, 8]), vec![3, 6, 7]);
        assert!(missing_frames(&[1, 2, 3]).is_empty());
        assert!(missing_frames(&[7]).is_empty());
        assert!(missing_frames(&[]).is_empty());
        assert!(missing_frames(&[1, 2, 99_000_000]).is_empty());
    }

    #[test]
    fn finds_size_outliers() {
        assert_eq!(size_outliers(&[100, 100, 100, 900]), vec![3]);
        assert!(size_outliers(&[100, 100, 100, 200]).is_empty());
        assert!(size_outliers(&[100, 9000]).is_empty());
    }
}
