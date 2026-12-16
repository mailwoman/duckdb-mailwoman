#!/usr/bin/env python3
"""Append DuckDB's 512-byte loadable extension metadata footer to a compiled shared library.

Matches the binary footer specification in `duckdb/extension-ci-tools`:
- WebAssembly custom-section prefix (`duckdb_signature`)
- Eight 32-byte null-padded ASCII fields (in reverse field order)
- 256-byte zeroed signature slot
"""

import argparse
import shutil


def start_signature() -> bytes:
    out = bytearray()
    out += (0).to_bytes(1, byteorder="big")
    out += (147).to_bytes(1, byteorder="big")
    out += (4).to_bytes(1, byteorder="big")
    out += (16).to_bytes(1, byteorder="big")
    out += b"duckdb_signature"
    out += (128).to_bytes(1, byteorder="big")
    out += (4).to_bytes(1, byteorder="big")
    return bytes(out)


def padded_byte_string(value: str) -> bytes:
    encoded = value.encode("ascii")
    if len(encoded) > 32:
        raise ValueError(f"metadata field exceeds 32 bytes: {value!r}")
    return encoded + b"\x00" * (32 - len(encoded))


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Append DuckDB extension metadata footer to a compiled shared library."
    )
    parser.add_argument(
        "-l", "--library-file", required=True, help="Path to compiled shared library (.so/.dylib/.dll)"
    )
    parser.add_argument(
        "-n", "--extension-name", default="mailwoman", help="Extension name (default: mailwoman)"
    )
    parser.add_argument(
        "-o", "--out-file", default="", help="Output .duckdb_extension path"
    )
    parser.add_argument(
        "-p", "--duckdb-platform", required=True, help="DuckDB platform (e.g. linux_amd64, osx_arm64, windows_amd64)"
    )
    parser.add_argument(
        "-dv", "--duckdb-version", default="v1.2.0", help="DuckDB C API version (default: v1.2.0)"
    )
    parser.add_argument(
        "-ev", "--extension-version", default="0.1.0", help="Extension version (default: 0.1.0)"
    )
    parser.add_argument(
        "--abi-type", default="C_STRUCT", help="Extension ABI type (default: C_STRUCT)"
    )
    args = parser.parse_args()

    out_file = args.out_file or f"{args.extension_name}.duckdb_extension"
    tmp_file = f"{out_file}.tmp"
    shutil.copyfile(args.library_file, tmp_file)

    with open(tmp_file, "ab") as fh:
        fh.write(start_signature())
        fh.write(padded_byte_string(""))  # FIELD8 (unused)
        fh.write(padded_byte_string(""))  # FIELD7 (unused)
        fh.write(padded_byte_string(""))  # FIELD6 (unused)
        fh.write(padded_byte_string(args.abi_type))  # FIELD5 (abi_type)
        fh.write(padded_byte_string(args.extension_version))  # FIELD4 (extension_version)
        fh.write(padded_byte_string(args.duckdb_version))  # FIELD3 (duckdb_version / C API version)
        fh.write(padded_byte_string(args.duckdb_platform))  # FIELD2 (duckdb_platform)
        fh.write(padded_byte_string("4"))  # FIELD1 (magic version)
        fh.write(b"\x00" * 256)  # signature placeholder

    shutil.move(tmp_file, out_file)
    print(
        f"Wrote {out_file} (platform={args.duckdb_platform}, abi={args.abi_type}, "
        f"c_api={args.duckdb_version}, ext_version={args.extension_version})"
    )


if __name__ == "__main__":
    main()
