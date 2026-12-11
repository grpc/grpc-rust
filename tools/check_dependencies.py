#!/usr/bin/env python3
"""
Checks that the workspace's dependencies follow our policies:

1. Every dependency is declared once, in the root `Cargo.toml`'s
   `[workspace.dependencies]` table, with `default-features = false` and no
   other features.  Workspace crates inherit them with `workspace = true` and
   enable the features (including `default-features = true`) they need.

   The one exception is a crates.io dependency on a crate that is also a
   workspace member (e.g. `xds-client` uses `tonic` from crates.io because
   `envoy-types` does).  Those cannot share the workspace entry's name, so
   they are declared directly.

2. `Cargo.lock` locks every direct dependency to exactly the minimum version
   allowed by its version requirement.  `Cargo.lock` is not committed; CI
   generates it with tools/generate_lockfile.sh (all dependencies, including
   transitive ones, at their minimum versions) and uses it for most jobs, so
   that the versions we declare are the versions we build and test against.

   This check fails if a declared minimum can't be selected, e.g. because it
   was yanked, or because the minimum version of some other crate in the
   dependency tree requires a newer version.  Raise the minimum version in
   `[workspace.dependencies]` to the version reported as locked.

To generate the lockfile used by CI, run tools/generate_lockfile.sh (requires
a nightly toolchain).
"""

import json
import os
import re
import subprocess
import sys
import tomllib

DEP_TABLES = ("dependencies", "dev-dependencies", "build-dependencies")
WORKSPACE_ENTRY_KEYS = {"version", "path", "package", "default-features"}
INHERITED_ENTRY_KEYS = {"workspace", "features", "optional", "default-features"}

VERSION_RE = re.compile(r"^(\d+)(?:\.(\d+))?(?:\.(\d+))?(-[0-9A-Za-z.-]+)?$")


def parse_version(s):
    m = VERSION_RE.match(s)
    if not m:
        return None
    major, minor, patch, pre = m.groups()
    return (int(major), int(minor or 0), int(patch or 0), pre or "")


def compat_key(v):
    """The portion of a version that must match for caret compatibility."""
    major, minor, patch, _ = v
    if major > 0:
        return (major,)
    if minor > 0:
        return (0, minor)
    return (0, 0, patch)


def floor_of(req):
    """Returns the minimum version allowed by a simple version requirement, or
    None if the requirement is too complex for this check to handle."""
    req = req.strip()
    if "," in req or "*" in req or req.startswith(("<", ">")):
        return None
    for prefix in ("^", "=", "~"):
        if req.startswith(prefix):
            req = req[len(prefix):].strip()
            break
    return parse_version(req)


def dep_tables(doc):
    """Yields (description, table) for every dependency table in a manifest."""
    for t in DEP_TABLES:
        if t in doc:
            yield t, doc[t]
    for target, tdoc in doc.get("target", {}).items():
        for t in DEP_TABLES:
            if t in tdoc:
                yield f"target.'{target}'.{t}", tdoc[t]


def check_workspace_dependencies(meta):
    errors = []
    root = meta["workspace_root"]
    member_names = {
        p["name"] for p in meta["packages"] if p["id"] in meta["workspace_members"]
    }

    with open(os.path.join(root, "Cargo.toml"), "rb") as f:
        ws_deps = tomllib.load(f).get("workspace", {}).get("dependencies", {})
    for name, entry in ws_deps.items():
        where = f"Cargo.toml: [workspace.dependencies] {name}"
        if not isinstance(entry, dict):
            errors.append(f"{where}: must be a table with default-features = false")
            continue
        extra = set(entry) - WORKSPACE_ENTRY_KEYS
        if extra:
            errors.append(
                f"{where}: must not set {', '.join(sorted(extra))} (set features "
                "in the crates that use it)"
            )
        if entry.get("default-features") is not False:
            errors.append(f"{where}: must set default-features = false")

    used = set()
    for pkg in meta["packages"]:
        if pkg["id"] not in meta["workspace_members"]:
            continue
        manifest = pkg["manifest_path"]
        rel = os.path.relpath(manifest, root)
        with open(manifest, "rb") as f:
            doc = tomllib.load(f)
        for table_name, table in dep_tables(doc):
            for name, spec in table.items():
                where = f"{rel}: [{table_name}] {name}"
                if isinstance(spec, dict) and spec.get("workspace") is True:
                    used.add(name)
                    if name not in ws_deps:
                        errors.append(f"{where}: not in [workspace.dependencies]")
                    extra = set(spec) - INHERITED_ENTRY_KEYS
                    if extra:
                        errors.append(
                            f"{where}: must not set {', '.join(sorted(extra))}"
                        )
                    continue
                # Allowed exception: a crates.io copy of a workspace crate.
                if isinstance(spec, dict):
                    is_registry = not ({"path", "git", "registry"} & set(spec))
                    crate = spec.get("package", name)
                else:
                    is_registry, crate = True, name
                if is_registry and crate in member_names:
                    continue
                errors.append(
                    f"{where}: must be declared in the root Cargo.toml's "
                    "[workspace.dependencies] and used with `workspace = true`"
                )

    for name in sorted(set(ws_deps) - used):
        errors.append(
            f"Cargo.toml: [workspace.dependencies] {name}: unused; remove it"
        )
    return errors


def check_minimal_versions(meta):
    members = set(meta["workspace_members"])
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

    errors = []
    for member_id in sorted(members):
        pkg = packages[member_id]
        # Resolved dependency versions, keyed by package name.
        resolved = {}
        for d in nodes[member_id]["deps"]:
            dep_pkg = packages[d["pkg"]]
            if dep_pkg["source"] is None:
                continue
            resolved.setdefault(dep_pkg["name"], set()).add(dep_pkg["version"])

        for dep in pkg["dependencies"]:
            if dep["source"] is None:  # path dependency
                continue
            floor = floor_of(dep["req"])
            if floor is None:
                print(
                    f"warning: {pkg['name']}: skipping {dep['name']} "
                    f"(unsupported requirement {dep['req']!r})",
                    file=sys.stderr,
                )
                continue
            candidates = [
                v for v in resolved.get(dep["name"], ())
                if (pv := parse_version(v)) and compat_key(pv) == compat_key(floor)
            ]
            if not candidates:
                # Not activated (e.g. a dependency for a different target).
                continue
            if not any(parse_version(v) == floor for v in candidates):
                errors.append(
                    f"{pkg['name']}: {dep['name']} = {dep['req']!r} is locked "
                    f"to {', '.join(sorted(candidates))}"
                )
    return sorted(set(errors))


def cargo_metadata(*args):
    return json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", *args]
        )
    )


def main():
    failed = False

    # This check doesn't need dependency resolution, so it can report problems
    # even if resolution would fail.
    errors = check_workspace_dependencies(cargo_metadata("--no-deps"))
    if errors:
        failed = True
        print("Dependencies not declared according to policy:\n")
        for e in errors:
            print(f"  {e}")
        print()

    root = cargo_metadata("--no-deps")["workspace_root"]
    if not os.path.exists(os.path.join(root, "Cargo.lock")):
        print("Cargo.lock not found; generate it first with "
              "tools/generate_lockfile.sh")
        return 1
    errors = check_minimal_versions(cargo_metadata("--locked", "--all-features"))
    if errors:
        failed = True
        print("Cargo.lock does not contain the minimum versions of these "
              "direct dependencies:\n")
        for e in errors:
            print(f"  {e}")
        print()

    if failed:
        print(__doc__.strip())
        return 1
    print("All dependencies are declared in [workspace.dependencies] and "
          "locked to their minimum versions.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
