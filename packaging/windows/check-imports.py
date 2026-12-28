"""Fails if a Windows binary under <folder> needs the Visual C++ runtime DLLs.

    python check-imports.py <folder>

They are missing from a fresh Windows, and the GPL does not let us ship them
beside the program: our binaries link the runtime statically (spec 55).
Reads the import table of each .exe and .dll (Microsoft's PE format
specification).
"""

import pathlib
import re
import struct
import sys

RUNTIME = re.compile(r"(vcruntime|msvcp|concrt|vcomp)\d+", re.IGNORECASE)


def imports(data):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe : pe + 4] != b"PE\0\0":
        raise ValueError("not a PE file")
    section_count = struct.unpack_from("<H", data, pe + 6)[0]
    optional_size = struct.unpack_from("<H", data, pe + 20)[0]
    optional = pe + 24
    is_64_bit = struct.unpack_from("<H", data, optional)[0] == 0x20B
    directories = optional + (112 if is_64_bit else 96)
    table = struct.unpack_from("<I", data, directories + 8)[0]
    if table == 0:
        return []
    sections = [
        struct.unpack_from("<4I", data, optional + optional_size + 40 * i + 8)
        for i in range(section_count)
    ]

    def offset(address):
        for _, start, size, raw in sections:
            if start <= address < start + size:
                return address - start + raw
        raise ValueError(f"address {address:#x} is in no section")

    names = []
    entry = offset(table)
    while name := struct.unpack_from("<I", data, entry + 12)[0]:
        at = offset(name)
        names.append(data[at : data.index(b"\0", at)].decode("ascii"))
        entry += 20
    return names


def main():
    root = pathlib.Path(sys.argv[1])
    binaries = [p for p in root.rglob("*") if p.suffix.lower() in (".exe", ".dll")]
    if not binaries:
        sys.exit(f"no .exe or .dll in {root}")
    failed = False
    for path in sorted(binaries):
        needed = [n for n in imports(path.read_bytes()) if RUNTIME.match(n)]
        if needed:
            failed = True
            print(f"{path.relative_to(root)} needs {', '.join(needed)}", file=sys.stderr)
    sys.exit(1 if failed else 0)


main()
