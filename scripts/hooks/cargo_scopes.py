from __future__ import annotations
import tomllib
from pathlib import Path
from gate_git import GateError, _show


def _is_supported_manifest(path: str) -> bool:
    return Path(path).name == "Cargo.toml"


def _is_supported_lock(path: str) -> bool:
    return Path(path).name == "Cargo.lock"


def _scope_for_path(path: str, target: str, repo: Path) -> tuple[str, str]:
    parts = Path(path).parts
    if path.startswith("/") or ".." in parts:
        raise GateError(f"unsafe dependency path: {path!r}")
    directories = [Path(*parts[:index]).as_posix() for index in range(len(parts))]
    if Path(path).name == "Cargo.toml":
        for directory in reversed(directories):
            lock = (Path(directory) / "Cargo.lock").as_posix() if directory != "." else "Cargo.lock"
            try:
                _show(repo, target, lock)
                return path, lock
            except GateError:
                continue
        raise GateError(f"Cargo.toml {path} has no ancestor Cargo.lock at pushed commit {target}")
    if Path(path).name == "Cargo.lock":
        for directory in reversed(directories):
            manifest = (Path(directory) / "Cargo.toml").as_posix() if directory != "." else "Cargo.toml"
            try:
                _show(repo, target, manifest)
                return manifest, path
            except GateError:
                continue
        raise GateError(f"Cargo.lock {path} has no ancestor Cargo.toml at pushed commit {target}")
    raise GateError(f"unsupported dependency manifest or lockfile: {path}; this gate currently validates Cargo scopes")


def _cargo_packages(lock_bytes: bytes, path: str) -> dict[tuple[str, str], list[str]]:
    try:
        document = tomllib.loads(lock_bytes.decode("utf-8"))
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as error:
        raise GateError(f"invalid Cargo.lock {path}: {error}") from error
    package_entries = document.get("package", [])
    if not isinstance(package_entries, list):
        raise GateError(f"invalid package list in Cargo.lock {path}")
    packages: dict[tuple[str, str], set[str]] = {}
    for index, package in enumerate(package_entries):
        if not isinstance(package, dict):
            raise GateError(f"invalid package entry {index} in Cargo.lock {path}")
        name = package.get("name")
        version = package.get("version")
        if not isinstance(name, str) or not name.strip() or not isinstance(version, str) or not version.strip():
            raise GateError(f"package entry {index} in Cargo.lock {path} requires non-empty name and version")
        source = package.get("source", "local")
        if not isinstance(source, str) or not source.strip():
            raise GateError(f"package {name} in Cargo.lock {path} has an invalid source")
        checksum = package.get("checksum")
        if checksum is not None and (not isinstance(checksum, str) or not checksum.strip()):
            raise GateError(f"package {name} in Cargo.lock {path} has an invalid checksum")
        revision = f"{version}#{checksum}" if isinstance(checksum, str) else version
        packages.setdefault((name, source), set()).add(revision)
    return {identity: sorted(versions) for identity, versions in packages.items()}


def _direct_dependency_names(manifest_bytes: bytes, path: str) -> set[str]:
    try:
        document = tomllib.loads(manifest_bytes.decode("utf-8"))
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as error:
        raise GateError(f"invalid Cargo.toml {path}: {error}") from error
    names: set[str] = set()

    def add_table(table: object) -> None:
        if not isinstance(table, dict):
            return
        for declared_name, spec in table.items():
            actual_name = spec.get("package", declared_name) if isinstance(spec, dict) else declared_name
            if isinstance(actual_name, str):
                names.add(actual_name)

    for table_name in ("dependencies", "dev-dependencies", "build-dependencies"):
        add_table(document.get(table_name))
    add_table(document.get("workspace", {}).get("dependencies") if isinstance(document.get("workspace"), dict) else None)
    targets = document.get("target")
    if isinstance(targets, dict):
        for target in targets.values():
            if isinstance(target, dict):
                for table_name in ("dependencies", "dev-dependencies", "build-dependencies"):
                    add_table(target.get(table_name))
    return names


def _package_changes(
    old: dict[tuple[str, str], list[str]],
    new: dict[tuple[str, str], list[str]],
    direct_names: set[str],
) -> tuple[list[dict[str, str]], list[dict[str, str]]]:
    direct: list[dict[str, str]] = []
    transitive: list[dict[str, str]] = []
    for name, source in sorted(set(old) | set(new)):
        before = old.get((name, source), [])
        after = new.get((name, source), [])
        if before == after:
            continue
        change = {
            "name": name,
            "source": source,
            "from": ",".join(before) if before else "absent",
            "to": ",".join(after) if after else "absent",
        }
        (direct if name in direct_names else transitive).append(change)
    return direct, transitive
