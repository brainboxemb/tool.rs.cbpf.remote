"""Collect license evidence for packages compiled into the Standard build.

This is an inventory for review, not a decision about redistribution rights.
"""
import hashlib
import json
from pathlib import Path
import shutil
import tempfile
import tomllib


# Reviewed package-local resource notice paths, not a claim that every
# optional font is linked into the executable. Never collect font binaries.
FONT_NOTICE_PACKAGE = "registry+https://github.com/rust-lang/crates.io-index#epaint_default_fonts@0.37.0"
FONT_NOTICE_PATHS = (
    "fonts/Hack-Regular.txt",
    "fonts/OFL.txt",
    "fonts/UFL.txt",
    "fonts/egui-icons.txt",
    "fonts/emoji-icon-font-mit-license.txt",
)


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def manifest(path: Path) -> dict:
    return tomllib.loads(path.read_text(encoding="utf-8"))


def package_value(data: dict, root: Path, key: str):
    """Resolve Cargo package-field inheritance, including its relative base."""
    package = data["package"]
    value = package.get(key)
    if not isinstance(value, dict) or value.get("workspace") is not True:
        return value, root
    if isinstance(package.get("workspace"), str):
        candidates = [root / package["workspace"]]
    else:
        candidates = [root, *root.parents]
    for folder in candidates:
        file = folder / "Cargo.toml"
        if not file.is_file():
            continue
        workspace = manifest(file).get("workspace")
        if workspace is not None:
            return workspace.get("package", {}).get(key), folder.resolve()
    return None, root


def compiled_packages(data: dict, binary: Path) -> dict:
    """Require a successful locked build with the actual application artifact."""
    rows = data.get("artifacts")
    command = data.get("command", [])
    if (data.get("exit_code") != 0 or command[:2] != ["cargo", "build"]
            or "--locked" not in command or not isinstance(rows, list) or not rows
            or data.get("artifact_count") != len(rows)):
        raise ValueError("Missing successful build compiler evidence")
    packages = {}
    application = False
    for row in rows:
        identity, path = row.get("package_id"), row.get("manifest_path")
        if not isinstance(identity, str) or not identity or not isinstance(path, str) or not path:
            raise ValueError("Compiler artifact lacks package identity or manifest path")
        root = Path(path).resolve(strict=True)
        if root.name != "Cargo.toml" or not root.is_file():
            raise ValueError("Compiler artifact has an invalid manifest")
        record = (root, row.get("workspace") is True)
        if identity in packages and packages[identity] != record:
            raise ValueError("Conflicting manifest paths for one package")
        packages[identity] = record
        executable = row.get("executable")
        if record[1] and isinstance(executable, str) and Path(executable).resolve() == binary.resolve():
            application = True
    if not application:
        raise ValueError("Compiler evidence does not identify this executable")
    return packages


def copy_notice(path: Path, root: Path, destination: Path, review: list) -> dict | None:
    try:
        # Never follow a license-file declaration or symlink outside its package.
        actual = path.resolve(strict=True)
        if not actual.is_relative_to(root):
            review.append("License file points outside its package")
            return None
        relative = actual.relative_to(root).as_posix()
        if not actual.is_file():
            review.append("License path is not a regular file")
            return None
        if actual.stat().st_size > 8 * 1024 * 1024:
            review.append(f"License file requires manual review: {relative} (over 8 MiB)")
            return None
        target = destination / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(actual, target)
        return {"path": relative, "sha256": digest(target), "bytes": target.stat().st_size}
    except (OSError, RuntimeError, ValueError):
        review.append("License file missing or unreadable")
        return None


def package_notice(identity: str, manifest_path: Path, workspace: bool, project: Path,
                   destination: Path) -> dict:
    data = manifest(manifest_path)
    root = manifest_path.parent
    package = data["package"]
    name = package.get("name")
    version, _ = package_value(data, root, "version")
    if not isinstance(name, str) or not isinstance(version, str):
        raise ValueError("Compiled package name/version unavailable")
    review = []
    if workspace:
        # Cargo path package IDs include machine-local absolute paths.
        identifier = f"workspace:{root.relative_to(project).as_posix()}#{name}@{version}"
    elif identity.startswith(("registry+", "git+")):
        identifier = identity
    else:
        identifier = f"local:{name}@{version}"
        review.append("Non-workspace path package; review source identity")
    license_value, _ = package_value(data, root, "license")
    declared, base = package_value(data, root, "license-file")
    if not isinstance(license_value, str) or not license_value.strip():
        license_value = None
    if not isinstance(declared, str) or not declared.strip():
        declared = None
    if not license_value and not declared:
        review.append("No manifest license or license-file declaration")
    files = []
    candidates = []
    if declared:
        candidates.append(base / declared)
    prefixes = ("license", "licence", "copying", "notice", "copyright", "unlicense", "third-party", "third_party")
    candidates.extend(path for path in sorted(root.iterdir())
                      if path.name.lower().startswith(prefixes) and not path.is_dir())
    for path in candidates:
        row = copy_notice(path, root, destination, review)
        if row and row not in files:
            files.append(row)
    if not files:
        review.append("No top-level package license text collected" if name == "epaint_default_fonts"
                      else "No package-local license text collected")
    if name == "epaint_default_fonts":
        if identity != FONT_NOTICE_PACKAGE or version != "0.37.0":
            review.append("Embedded font notice paths require source/version review")
        else:
            for relative in FONT_NOTICE_PATHS:
                row = copy_notice(root / relative, root, destination, review)
                if row is None:
                    review.append(f"Embedded font notice missing or unreadable: {relative}")
                elif row not in files:
                    files.append(row)
    return {"package_id": identifier, "name": name, "version": version,
            "license": license_value, "license_file_declared": bool(declared),
            "workspace": workspace, "files": sorted(files, key=lambda row: row["path"]),
            "review": sorted(set(review))}


def collect_license_evidence(compiler: Path, binary: Path, output: Path, project: Path) -> dict:
    """Replace stale inventory and bind it to the tested executable and build."""
    if output.is_symlink() or (output.exists() and not output.is_dir()):
        raise ValueError("Unexpected license evidence output")
    if output.exists():
        shutil.rmtree(output)
    project = project.resolve(strict=True)
    data = json.loads(compiler.read_text(encoding="utf-8"))
    packages = compiled_packages(data, binary)
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".license-evidence-", dir=output.parent) as temp:
        staging = Path(temp)
        rows = []
        # Directory numbers are internal locators, not identifiers or license names.
        for index, (identity, (path, workspace)) in enumerate(sorted(packages.items()), 1):
            folder = f"packages/{index:04d}"
            row = package_notice(identity, path, workspace, project, staging / folder)
            row["folder"] = folder
            rows.append(row)
        if len({row["package_id"] for row in rows}) != len(rows):
            raise ValueError("Ambiguous published package identity")
        project_review = []
        project_files = []
        candidates = [project / "LICENSE"]
        upstream = project / "LICENSES"
        if upstream.is_dir():
            candidates.extend(path for path in sorted(upstream.iterdir()) if not path.is_dir())
        for path in candidates:
            row = copy_notice(path, project, staging / "project", project_review)
            if row:
                project_files.append(row)
        report = {"schema": 1, "binary_sha256": digest(binary),
                  "compiler_evidence_sha256": digest(compiler),
                  "package_count": len(rows), "packages": sorted(rows, key=lambda row: row["package_id"]),
                  "project_files": project_files, "project_review": project_review,
                  "scope": "Compiled Cargo packages, including build-time dependencies; not proof of linkage or redistribution rights.",
                  "remaining_review": ["Embedded Python modules and their separate notices",
                                       "Fonts and other embedded resources",
                                       "Native/system library obligations and notice completeness"]}
        (staging / "inventory.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        staging.rename(output)
    return report
