#!/usr/bin/env python3
"""Independent check with the official OpenEXR library.

    pip install -r tests/crosscheck-requirements.txt
    python tests/crosscheck.py SOURCE OUTPUT

The program writes and checks its files with the same Rust library. A mistake in that
library could go unnoticed. This script reads every EXR of both folders with the C++
library of the OpenEXR project and compares parts, channels, bit depths, attributes and
pixels, bit by bit.

It covers what that library reads: no separate resolution levels and no deep data.
Exit code 0 if everything matches, 1 otherwise.
"""

import sys
from pathlib import Path

import numpy as np
import OpenEXR

# These may change: they belong to the compression method.
VOLATILE = {"compression", "chunkCount", "dwaCompressionLevel"}

# Integer type of the same width, for comparing bits.
BIT_VIEW = {
    np.dtype("float16"): np.uint16,
    np.dtype("float32"): np.uint32,
    np.dtype("uint32"): np.uint32,
}


def snapshot(path):
    """Everything in the file, with every channel on its own."""
    with OpenEXR.File(str(path), separate_channels=True) as f:
        return [
            {
                "name": part.name(),
                "header": dict(part.header),
                "pixels": {name: channel.pixels for name, channel in part.channels.items()},
            }
            for part in f.parts
        ]


def bits_equal(a, b):
    """Compare bit patterns, not numbers.

    NaN is never equal to itself, so an exact copy with NaN pixels would look broken.
    The other way round, 0.0 equals -0.0 although the bits differ.
    """
    if a.dtype != b.dtype or a.shape != b.shape:
        return False
    view = BIT_VIEW[a.dtype]
    a, b = np.ascontiguousarray(a), np.ascontiguousarray(b)
    return np.array_equal(a.view(view), b.view(view))


def same_value(a, b):
    """Compare two header values."""
    if isinstance(a, np.ndarray) or isinstance(b, np.ndarray):
        return np.array_equal(np.asarray(a), np.asarray(b))
    if isinstance(a, (tuple, list)) and isinstance(b, (tuple, list)):
        return len(a) == len(b) and all(map(same_value, a, b))
    try:
        if bool(a == b):
            return True
    except Exception:
        pass
    # Some header objects have no comparison of their own, for example channel lists.
    # Bit depths do not show in that text, they are compared with the pixels.
    return repr(a) == repr(b)


def verify(original, written):
    """Return None if everything matches, otherwise the first difference as text."""
    if len(original) != len(written):
        return f"number of parts {len(original)} -> {len(written)}"
    for i, (a, b) in enumerate(zip(original, written)):
        if a["name"] != b["name"]:
            return f"part {i}: name {a['name']!r} -> {b['name']!r}"
        if set(a["pixels"]) != set(b["pixels"]):
            return f"part {i}: channels differ: {sorted(set(a['pixels']) ^ set(b['pixels']))}"
        for name, pixels in a["pixels"].items():
            if not bits_equal(pixels, b["pixels"][name]):
                return f"part {i}, channel {name}: pixels, size or bit depth differ"
        for key, value in a["header"].items():
            if key in VOLATILE:
                continue
            if key not in b["header"]:
                return f"part {i}: attribute {key!r} is missing"
            if not same_value(value, b["header"][key]):
                return f"part {i}: attribute {key!r} differs"
    return None


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    source, output = Path(sys.argv[1]), Path(sys.argv[2])
    files = sorted(p for p in source.rglob("*") if p.suffix.lower() == ".exr" and p.is_file())
    if not files:
        print(f"no EXR files in {source}")
        return 1
    problems = 0
    for path in files:
        relative = path.relative_to(source)
        try:
            problem = verify(snapshot(path), snapshot(output / relative))
        except Exception as e:
            problem = f"could not be read: {e}"
        problems += problem is not None
        print(f"{'ok   ' if problem is None else 'ERROR'}  {relative}  {problem or ''}".rstrip())
    print(f"{len(files) - problems} of {len(files)} files match")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
