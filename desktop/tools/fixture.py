"""Produce the same anonymous USN fixture as NTFS-Tracer/tools/ReadmeDemo."""
import datetime
from pathlib import Path
import struct
import sys


def write_fixture(output):
    epoch = datetime.datetime(1601, 1, 1)
    when = datetime.datetime(2026, 1, 15, 13)
    ticks = int((when - epoch).total_seconds()) * 10_000_000
    seq = 1 << 48

    def record(name, file, reason, second):
        data = name.encode("utf-16-le")
        length = (60 + len(data) + 7) & ~7
        header = struct.pack("<IHHQQQQIIIIHH", length, 2, 0, seq + file, seq + 5,
                             output.tell(), ticks + second * 10_000_000, reason,
                             0, 0, 32, len(data), 60)
        output.write((header + data).ljust(length, b"\0"))

    names = ["meeting-notes", "budget", "inventory", "architecture",
             "release-plan", "case-notes", "project-brief", "worklog"]
    for index in range(128):
        prefix = names[index % 8] if index % 16 else "report"
        suffix = ["xlsx", "docx", "pdf"][index % 3]
        for delta, flag in enumerate([0x100, 2, 0x80000000]):
            record(f"{prefix}-{index+1:03}.{suffix}", 100 + index, flag, index - 129 + delta)
    record("sdelete64.exe", 45, 0x100, -2)
    record("SDELETE64.EXE-A1B2C3D4.pf", 46, 0x100, -1)
    record("report-draft.docx", 42, 0x100, 0)
    record("case-notes.txt", 43, 0x100, 1)
    record("report-draft.docx", 42, 2, 2)
    record("timeline.csv", 44, 0x100, 3)
    record("report-draft.docx", 42, 0x1000, 4)
    record("report-final.docx", 42, 0x2000, 4)
    record("report-final.docx", 42, 0x80000000, 5)


if __name__ == "__main__":
    with Path(sys.argv[1]).open("xb") as handle:
        write_fixture(handle)
