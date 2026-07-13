#!/usr/bin/env python3
"""Validate WISP-TS-ARCH-001..006,011 from Cargo metadata on stdin."""
import json
import sys

metadata = json.load(sys.stdin)
packages = {package["name"]: package for package in metadata["packages"]}
workspace = {packages_by_id for packages_by_id in metadata["workspace_members"]}
names = {package["id"]: package["name"] for package in metadata["packages"]}

required = {
    "wisp-desktop", "wisp-domain", "wisp-application", "wisp-workspace",
    "wisp-persistence", "wisp-provider-copilot", "wisp-provider-mock", "wisp-ui-egui",
}
missing = required - packages.keys()
if missing:
    raise SystemExit(f"missing workspace packages: {sorted(missing)}")

deps = {
    name: {dependency["name"] for dependency in package["dependencies"]}
    for name, package in packages.items() if package["id"] in workspace
}
if any(name.startswith("wisp-") for name in deps["wisp-domain"]):
    raise SystemExit("wisp-domain may not depend on another WISP crate")

for name, package_deps in deps.items():
    if "github-copilot-sdk" in package_deps and name != "wisp-provider-copilot":
        raise SystemExit(f"{name} illegally depends on github-copilot-sdk")
    if ({"egui", "eframe"} & package_deps) and name not in {"wisp-ui-egui", "wisp-desktop"}:
        raise SystemExit(f"{name} illegally depends on egui/eframe")

allowed_wisp = {
    "wisp-domain": set(),
    "wisp-application": {"wisp-domain", "wisp-provider-mock"},
    "wisp-workspace": {"wisp-domain"},
    "wisp-persistence": {"wisp-domain"},
    "wisp-provider-copilot": {"wisp-domain"},
    "wisp-provider-mock": {"wisp-domain"},
    "wisp-ui-egui": {"wisp-domain", "wisp-application"},
    "wisp-desktop": required - {"wisp-desktop"},
}
for name, permitted in allowed_wisp.items():
    actual = {dependency for dependency in deps[name] if dependency.startswith("wisp-")}
    illegal = actual - permitted
    if illegal:
        raise SystemExit(f"{name} has forbidden WISP dependencies: {sorted(illegal)}")

print("Cargo dependency boundaries satisfy WISP-TS-ARCH-001..006,011")

