"""Validate Classic captures and export the stills used by the documentation."""
import argparse
import gzip
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from PIL import Image

DIRECTORY = Path(__file__).resolve().parent
SCENES = (
    "00-all",
    "re",
    "repo",
    "report",
    "01-search",
    "02-history",
    "old-name",
    "03-hex",
    "08-return",
    "04-transactions",
    "05-timestamps",
    "06-leads",
    "07-lead-evidence",
)
TARGETS = {"search", "result", "history", "old", "new", "hex", "back", "transactions", "txrow", "leads", "leadrow"}


def encode(captures, output):
    points = {name: (int(x), int(y)) for name, x, y in
              (line.split() for line in (captures / "clicks.txt").read_text().splitlines())}
    sizes = set()
    for name in SCENES:
        with Image.open(captures / f"{name}.png") as image:
            sizes.add(image.size)
            image.verify()
    if len(sizes) != 1:
        raise ValueError("Capture size changed during the demo.")
    width, height = sizes.pop()
    for target in TARGETS:
        x, y = points[target]
        if not (0 <= x < width and 0 <= y < height):
            raise ValueError(f"Click is outside the capture: {target}")
    output.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(captures / "02-history.png", output / "file-history-dark.png")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", type=Path, help="Path to the built Windows ntfstracer-cli.exe.")
    parser.add_argument("--captures", type=Path, help="Use an existing set of captures instead of running WPF.")
    parser.add_argument("--output", type=Path, default=DIRECTORY.parents[1] / "docs/media")
    args = parser.parse_args()
    if args.captures:
        encode(args.captures, args.output)
        return
    if not args.engine:
        parser.error("--engine is required when capturing.")
    with TemporaryDirectory(prefix="ntfs-readme-") as temporary:
        scratch = Path(temporary)
        captures = scratch / "frames"
        captures.mkdir()
        (captures / "$LogFile").write_bytes(gzip.decompress((DIRECTORY / "synthetic-logfile.gz").read_bytes()))
        build = scratch / "build"
        subprocess.run(["dotnet", "build", str(DIRECTORY / "Capture.csproj"), "-c", "Release",
                        "--artifacts-path", str(build), f"-p:JournalIndexPath={args.engine.resolve()}"], check=True)
        subprocess.run(["dotnet", str(build / "bin/Capture/release/Capture.dll"), str(captures)], check=True)
        encode(captures, args.output)


if __name__ == "__main__":
    main()
