#!/usr/bin/env python3
"""Fail closed when a release staging directory contains development or secret material."""
from pathlib import Path
import sys

root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("dist")
if not root.exists():
    raise SystemExit(f"package root does not exist: {root}")

prohibited_names = {"tests", "fixtures", ".env", ".git", "target"}
secret_markers = (b"GITHUB_TOKEN=", b"GH_TOKEN=", b"OPENAI_API_KEY=", b"Authorization: Bearer")
for path in root.rglob("*"):
    if any(part in prohibited_names for part in path.parts):
        raise SystemExit(f"development material in package: {path}")
    if path.is_file() and path.stat().st_size <= 10_000_000:
        data = path.read_bytes()
        if any(marker in data for marker in secret_markers):
            raise SystemExit(f"credential marker in package: {path}")
print(f"package contents are free of known credentials and development fixtures: {root}")

