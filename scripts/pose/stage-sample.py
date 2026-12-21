#!/usr/bin/env python3
"""Stream Meta's resized archive and keep a training sample and a test reserve."""

import argparse
from contextlib import closing
import fcntl
from http.client import HTTPException
import json
from pathlib import Path, PurePosixPath
import shutil
import tarfile
import time
from types import SimpleNamespace
from urllib.request import Request, urlopen

from prepare import select_drawings


class ArchiveReader:
    def __init__(self, url):
        self.url = url
        self.offset = 0
        self.version = None
        self.length = None
        self.response = None
        self.next_progress = 1024 ** 3

    def close(self):
        if self.response is not None:
            self.response.close()
            self.response = None

    def connect(self):
        headers = {}
        if self.offset:
            headers["Range"] = f"bytes={self.offset}-"
            if self.version:
                headers["If-Range"] = self.version
        self.response = urlopen(Request(self.url, headers=headers), timeout=90)
        version = self.response.headers.get("ETag") or self.response.headers.get("Last-Modified")
        if self.offset:
            content_range = self.response.headers.get("Content-Range", "")
            if getattr(self.response, "status", None) != 206 or not content_range.startswith(f"bytes {self.offset}-"):
                raise ValueError(f"Cannot resume archive at byte {self.offset}")
            if self.version and self.version != version:
                raise ValueError("The source archive changed during download")
            print(f"Resume archive at byte {self.offset}", flush=True)
        else:
            self.version = version
            length = self.response.headers.get("Content-Length")
            self.length = int(length) if length else None

    def read(self, size):
        for attempt in range(6):
            try:
                if self.response is None:
                    self.connect()
                chunk = self.response.read(size)
                if not chunk and self.length is not None and self.offset < self.length:
                    raise OSError("Archive connection closed before the end")
                self.offset += len(chunk)
                if self.offset >= self.next_progress:
                    total = f" of {self.length}" if self.length is not None else ""
                    print(f"Read {self.offset}{total} archive bytes", flush=True)
                    self.next_progress += 1024 ** 3
                return chunk
            except (OSError, HTTPException) as error:
                self.close()
                if attempt == 5:
                    raise
                print(f"Archive read failed: {error}. Retry {attempt + 1}/5", flush=True)
                time.sleep(2 ** (attempt + 1))


def sample(annotations, size, seed, excluded_paths):
    options = SimpleNamespace(annotations=annotations, images=Path(), allow_partial=False,
                              subset_size=size, seed=seed)
    drawings, _ = select_drawings(options, excluded_paths)
    result = [{"id": drawing_id, "file": path.as_posix()} for drawing_id, path, _ in drawings]
    if len({item["file"] for item in result}) != len(result):
        raise ValueError("The sample contains repeated archive paths. Use a different seed.")
    return result


def stage(archive, destination, manifest):
    pending = {}
    for group, drawings in manifest.items():
        for drawing in drawings:
            name = drawing["file"]
            path = PurePosixPath(name)
            if not path.parts or path.parts[0] != "amateur_drawings" or ".." in path.parts:
                raise ValueError(f"Invalid Drawing path: {name}")
            target = destination / group / path
            if not target.is_file():
                pending[name] = target
    if not pending:
        return

    total = len(pending)
    print(f"Need {total} selected Drawings", flush=True)
    with closing(ArchiveReader(archive)) as stream, tarfile.open(fileobj=stream, mode="r|*") as bundle:
        for member in bundle:
            name = PurePosixPath(member.name).as_posix()
            if not member.isfile() or name not in pending:
                continue
            target = pending.pop(name)
            target.parent.mkdir(parents=True, exist_ok=True)
            temporary = target.with_suffix(".part")
            with bundle.extractfile(member) as source, temporary.open("wb") as output:
                shutil.copyfileobj(source, output)
            temporary.replace(target)
            complete = total - len(pending)
            if complete % 250 == 0 or not pending:
                print(f"Saved {complete}/{total} remaining Drawings", flush=True)
            if not pending:
                return
    raise ValueError(f"Archive ended before {len(pending)} selected Drawings arrived")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--annotations", type=Path, required=True)
    parser.add_argument("--destination", type=Path, required=True)
    parser.add_argument("--archive", default="https://dl.fbaipublicfiles.com/amateur_drawings/amateur_drawings.tar")
    parser.add_argument("--baseline-paths", type=Path, required=True, help="one archive path per line")
    parser.add_argument("--exclude-paths", type=Path, help="archive paths to exclude from training and validation")
    parser.add_argument("--size", type=int, required=True)
    parser.add_argument("--reserve-size", type=int, required=True)
    parser.add_argument("--seed", type=int, default=42)
    args = parser.parse_args()

    baseline_paths = args.baseline_paths.read_text(encoding="utf-8").splitlines()
    reserve = sample(args.annotations, args.reserve_size, args.seed + 1, baseline_paths)
    excluded = [item["file"] for item in reserve]
    if args.exclude_paths:
        excluded.extend(args.exclude_paths.read_text(encoding="utf-8").splitlines())
    train_validation = sample(args.annotations, args.size, args.seed, excluded)
    manifest = {"train-validation": train_validation, "test-reserve": reserve}
    args.destination.mkdir(parents=True, exist_ok=True)
    manifest_path = args.destination / "sample.json"
    formatted = json.dumps(manifest, indent=2) + "\n"
    with (args.destination / ".stage.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if manifest_path.exists():
            if manifest_path.read_text(encoding="utf-8") != formatted:
                parser.error("The destination already contains a different sample")
        else:
            pending_manifest = manifest_path.with_suffix(".part")
            pending_manifest.write_text(formatted, encoding="utf-8")
            pending_manifest.replace(manifest_path)
        stage(args.archive, args.destination, manifest)


if __name__ == "__main__":
    main()
