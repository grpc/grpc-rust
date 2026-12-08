#!/usr/bin/env python3
"""
Checks that every dependency of every workspace crate is declared once, in the
root `Cargo.toml`'s `[workspace.dependencies]` table, with
`default-features = false` and no other features.  Workspace crates inherit
them with `workspace = true` and enable the features (including
`default-features = true`) they need.

The one exception is a crates.io dependency on a crate that is also a
workspace member (e.g. `xds-client` uses `tonic` from crates.io because
`envoy-types` does).  Those cannot share the workspace entry's name, so they
are declared directly.
"""

import json
import os
import subprocess
import sys
import tomllib

DEP_TABLES = ("dependencies", "dev-dependencies", "build-dependencies")
WORKSPACE_ENTRY_KEYS = {"version", "path", "package", "default-features"}
INHERITED_ENTRY_KEYS = {"workspace", "features", "optional", "default-features"}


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


def cargo_metadata(*args):
    return json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", *args]
        )
    )


def main():
    errors = check_workspace_dependencies(cargo_metadata("--no-deps"))
    if errors:
        print("Dependencies not declared according to policy:\n")
        for e in errors:
            print(f"  {e}")
        print()
        print(__doc__.strip())
        return 1
    print("All dependencies are declared in [workspace.dependencies].")
    return 0


if __name__ == "__main__":
    sys.exit(main())
