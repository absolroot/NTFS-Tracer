"""Synthetic $LogFile using the same 36-page geometry as transaction_walk.rs."""
import struct
import sys
from pathlib import Path

size = 4096
image = bytearray(size * 36)
for index in (34, 35):
    start = index * size
    page = memoryview(image)[start:start+size]
    pos = 64
    lsn = (4 << 15) | ((start+pos)//8)
    page[:4] = b'RCRD'
    struct.pack_into('<HHQ', page, 4, 40, 9, lsn)
    struct.pack_into('<HHH', page, 20, 1, 1, pos+88)
    struct.pack_into('<QH', page, 32, lsn, 0x9876)
    struct.pack_into('<Q', page, pos, lsn)
    struct.pack_into('<I', page, pos+24, 40)
    struct.pack_into('<II', page, pos+32, 1, index+200)
    if index == 35:
        struct.pack_into('<I', page, pos+24, 48)
        struct.pack_into('<H', page, 24, pos+96)
        struct.pack_into('<10H', page, pos+48, 7, 7, 32, 8, 40, 8, 0, 0, 0x38, 0x20)
        struct.pack_into('<QQ', page, pos+80, 133537680000000000, 133537680030000000)
    else:
        struct.pack_into('<H', page, pos+48, 11)
    for sector in range(1,9):
        tail = sector*512 - 2
        page[40+2*sector:42+2*sector] = page[tail:tail+2]
        struct.pack_into('<H', page, tail, 0x9876)

with Path(sys.argv[1]).open("xb") as out:
    out.write(image)

with Path(sys.argv[1]).with_name("Clock.usn").open("xb") as out:
    for n, seconds in enumerate([120, 60, 1, 65]):
        data = f"note-{n}.txt".encode("utf-16-le")
        length = (60 + len(data) + 7) & ~7
        header = struct.pack("<IHHQQQQIIIIHH", length, 2, 0, (1<<48)+n+20, (1<<48)+5,
                             out.tell(), 133537680000000000 + seconds*10_000_000,
                             0x100, 0, 0, 32, len(data), 60)
        out.write((header + data).ljust(length, b'\x00'))
