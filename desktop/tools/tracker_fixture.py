"""Two synthetic Tracker-style tables and one CSV, with no extracted user data."""
from pathlib import Path
from contextlib import closing
import csv
import sqlite3
import sys

folder = Path(sys.argv[1])
db = folder / "Tracker.db"
with db.open("xb"):
    pass
with closing(sqlite3.connect(db)) as con, con:
    con.execute("CREATE TABLE USNJRNL (FileName TEXT, USN INTEGER, Tag, Note TEXT, Data BLOB, Ratio REAL)")
    con.executemany("INSERT INTO USNJRNL VALUES (?,?,?,?,?,?)",
                    ((f"항목-{i:03}.docx", i, None, "", b"\xab\xcd", 0.5)
                     for i in range(1,204)))
    con.execute('CREATE TABLE LogFile ("원본 위치" INTEGER PRIMARY KEY, Raw, Label) WITHOUT ROWID')
    con.execute("INSERT INTO LogFile VALUES (139328, X'', 'RCRD')")
with (folder / "Tracker.csv").open("x", encoding="utf-8-sig", newline="") as out:
    csv.writer(out).writerows([["FileName", "Path", "Path", ""],
                               ["memo,15.txt", "Q1", "Q2", "notes\narchive"],
                               ["value.txt", "0", "NULL", ""]])
