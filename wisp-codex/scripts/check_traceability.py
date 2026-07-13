#!/usr/bin/env python3
"""Validate traceability evidence against source and the read-only foundation corpus."""
import json
import re
from pathlib import Path

root = Path(__file__).resolve().parents[1]
manifest = json.loads((root / "tests/traceability.json").read_text(encoding="utf-8"))

def check_evidence(section):
    for requirement, evidence in section.items():
        if not evidence:
            raise SystemExit(f"{requirement} has no evidence")
        for reference in evidence:
            relative, separator, symbol = reference.partition("::")
            if not separator or not symbol:
                raise SystemExit(f"invalid evidence reference: {reference}")
            path = root / relative
            if not path.is_file():
                raise SystemExit(f"evidence file is missing: {relative}")
            if symbol not in path.read_text(encoding="utf-8", errors="ignore"):
                raise SystemExit(f"evidence symbol is missing: {reference}")

for section_name in ["acceptance", "technical_acceptance", "foundation_groups", "mandatory_r1"]:
    check_evidence(manifest[section_name])

expected_ac = {f"AC-{number:03d}" for number in range(1, 13)}
if set(manifest["acceptance"]) != expected_ac:
    raise SystemExit("functional acceptance coverage must be exactly AC-001..AC-012")

foundation = root.parent / "foundation"
technical_spec = foundation / "wisp-technical-specification.md"
if foundation.is_dir() and technical_spec.is_file():
    text = "\n".join(
        path.read_text(encoding="utf-8", errors="ignore")
        for path in foundation.rglob("*.md")
    )
    identifiers = set(re.findall(r"WISP-[A-Z]+(?:-[A-Z]+)+-[0-9]{3}", text))
    groups = manifest["foundation_groups"]
    uncovered = sorted(
        identifier for identifier in identifiers
        if not any(identifier.startswith(f"{group}-") for group in groups)
        and identifier not in manifest["technical_acceptance"]
    )
    if uncovered:
        raise SystemExit(f"foundation identifiers lack group coverage: {', '.join(uncovered[:10])}")
    technical_ids = set(re.findall(r"WISP-TS-AC-[A-Z]+-[0-9]{3}", technical_spec.read_text()))
    missing = sorted(technical_ids - set(manifest["technical_acceptance"]))
    if missing:
        raise SystemExit(f"technical acceptance criteria are missing: {', '.join(missing)}")

report = (root / "tests/traceability-report.md").read_text(encoding="utf-8")
for item in [
    *manifest["foundation_groups"],
    *manifest["technical_acceptance"],
    *manifest["mandatory_r1"],
    *manifest["explicit_deferrals"],
]:
    if item not in report:
        raise SystemExit(f"traceability report omits: {item}")

print("Traceability covers AC-001..012, all foundation groups, technical acceptance, R1 items, and deferrals")
