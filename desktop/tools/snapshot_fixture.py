"""Create a journal with a missing parent and a matching or reused FILE record."""
from io import BytesIO
from pathlib import Path
from struct import pack_into
from sys import argv
from fixture import write_fixture


def record(slot, seq, parent, names):
    b = bytearray(1024)
    pack_into("<4sHH", b, 0, b"FILE", 48, 3)
    pack_into("<HHHH", b, 16, seq, len(names), 56, 3)
    pack_into("<I", b, 28, len(b))
    pack_into("<I", b, 44, slot)
    pos = 56
    for attr_id, (name, ns) in enumerate(names, 1):
        encoded = name.encode("utf-16-le")
        length = (24 + 66 + len(encoded) + 7) & ~7
        pack_into("<II", b, pos, 0x30, length)
        pack_into("<HIH", b, pos + 14, attr_id, 66 + len(encoded), 24)
        pack_into("<Q", b, pos + 24, parent)
        pack_into("<BB", b, pos + 88, len(encoded)//2, ns)
        b[pos + 90:pos + 90 + len(encoded)] = encoded
        pos += length
    pack_into("<I", b, pos, 0xffffffff)
    pack_into("<I", b, 24, pos+8)
    pack_into("<H", b, 48, 0xabcd)
    for sector in (1, 2):
        b[48 + 2*sector:50 + 2*sector] = b[512*sector-2:512*sector]
        pack_into("<H", b, sector*512 - 2, 0xabcd)
    return b


def pair(folder, variant):
    folder.mkdir(parents=True, exist_ok=True)
    demo = BytesIO()
    write_fixture(demo)
    journal = bytearray(demo.getvalue())
    pos = 0
    while pos < len(journal):
        if int.from_bytes(journal[pos+8:pos+16], "little") == (1 << 48) + 42:
            pack_into("<Q", journal, pos + 16, (3 << 48) + 9)
        pos += int.from_bytes(journal[pos:pos+4], "little")
    root = (1 << 48) + 5
    snapshot = bytearray(1024*10)
    snapshot[5120:6144] = record(5, 1, root, [(".", 1)])
    names = [("검토 자료", 1), ("DOCUME~1", 2)]
    if variant == "multiple":
        names.append(("다른 이름", 1))
    snapshot[9216:] = record(9, 4 if variant == "reused" else 3, root, names)
    for name, content in [("$J", journal), ("$MFT", snapshot)]:
        with (folder / name).open("xb") as out:
            out.write(content)


if __name__ == "__main__":
    pair(Path(argv[1]), argv[2] if len(argv) > 2 else "matching")
