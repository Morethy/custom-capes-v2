#!/usr/bin/env python3
"""Pack data/26.3 into runtime/seedcracker_data.bin.gz for the .smod package."""

import argparse
import gzip
import struct
from pathlib import Path


def pack(root: Path) -> bytes:
    files = sorted(path for path in root.rglob("*") if path.is_file())
    if not files:
        raise SystemExit(f"no data files under {root}")
    if len(files) > 65535:
        raise SystemExit(f"{len(files)} files does not fit the u16 count")

    raw = bytearray(b"SCXD1\n")
    raw += struct.pack("<I", len(files))
    for path in files:
        name = path.relative_to(root).as_posix()
        data = path.read_bytes()
        encoded = name.encode("utf-8")
        if len(encoded) > 65535:
            raise SystemExit(f"path too long: {name}")
        raw += struct.pack("<H", len(encoded))
        raw += encoded
        raw += struct.pack("<Q", len(data))
        raw += data
    return gzip.compress(bytes(raw), compresslevel=9, mtime=0)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("data", type=Path, help="the generated data/26.3 folder")
    parser.add_argument("output", type=Path, help="runtime/seedcracker_data.bin.gz")
    args = parser.parse_args()
    blob = pack(args.data)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(blob)
    print(f"{args.output}: {len(blob)} bytes gzip")


if __name__ == "__main__":
    main()
