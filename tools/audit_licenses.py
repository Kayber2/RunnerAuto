#!/usr/bin/env python3
"""Audit Cargo runtime dependency licenses from the local Cargo source cache.

The script does not access the network. It reads Cargo.toml/Cargo.lock, walks the
locked dependency graph rooted at production dependencies, and copies original
LICENSE/COPYING/NOTICE files from local Cargo registry source directories.
Existing root LICENSE and manually maintained LICENSES documents are preserved.
Requires Python 3.11+ (tomllib).
"""
from __future__ import annotations

import argparse
import hashlib
import os
import re
import shutil
import sys
import tomllib
from collections import defaultdict, deque
from pathlib import Path

LEGAL_NAME = re.compile(r"^(license|copying|notice|copyright)(?:[._ -].*)?$", re.I)
LEGAL_README_NAME = re.compile(r"^readme(?:[._ -].*)?$", re.I)
LEGAL_README_CUES = re.compile(
    r"(?im)(?:^#{0,6}\s*(?:third[- ]party\s+)?(?:licen[cs]e|legal notices?|copyright|notices?)\b"
    r"|SPDX-License-Identifier|GNU GENERAL PUBLIC LICENSE|MIT License|Apache License)"
)


def parse_lock_dependency(value: str) -> tuple[str, str | None, str | None]:
    """Parse Cargo.lock dependency references such as `crate 1.2.3 (registry+...)`."""
    match = re.match(r"^([^ ]+)(?: ([^ ]+))?(?: \((.*)\))?$", value.strip())
    if not match:
        raise ValueError(f"Formato de dependência Cargo.lock não reconhecido: {value!r}")
    name, version, source = match.groups()
    return name, version, source


def direct_runtime_names(manifest: dict) -> set[str]:
    names = set(manifest.get("dependencies", {}).keys())
    for target_table in manifest.get("target", {}).values():
        if isinstance(target_table, dict):
            names.update(target_table.get("dependencies", {}).keys())
    # Nunca inclui build-dependencies ou dev-dependencies como runtime direto.
    return names


def resolve_runtime_closure(lock: dict, roots: set[str]) -> list[dict]:
    packages = lock.get("package", [])
    by_name: dict[str, list[dict]] = defaultdict(list)
    by_id: dict[tuple[str, str, str], dict] = {}
    for package in packages:
        by_name[package["name"]].append(package)
        by_id[(package["name"], package["version"], package.get("source", ""))] = package

    queue: deque[dict] = deque()
    for name in sorted(roots):
        candidates = by_name.get(name, [])
        # Os roots são pacotes registry resolvidos pelo Cargo. Se houver mais de
        # uma versão direta, todas são consideradas para não omitir notices.
        queue.extend(candidates)

    visited: dict[tuple[str, str, str], dict] = {}
    while queue:
        package = queue.popleft()
        package_id = (package["name"], package["version"], package.get("source", ""))
        if package_id in visited:
            continue
        visited[package_id] = package
        for raw_dep in package.get("dependencies", []):
            dep_name, dep_version, dep_source = parse_lock_dependency(raw_dep)
            candidates = by_name.get(dep_name, [])
            for candidate in candidates:
                if dep_version is not None and candidate["version"] != dep_version:
                    continue
                if dep_source is not None and candidate.get("source", "") != dep_source:
                    continue
                queue.append(candidate)
    return sorted(visited.values(), key=lambda p: (p["name"].lower(), p["version"], p.get("source", "")))


def cargo_source_dirs(cargo_home: Path) -> list[Path]:
    src = cargo_home / "registry" / "src"
    if not src.is_dir():
        return []
    return [path for path in src.iterdir() if path.is_dir()]


def locate_package_source(package: dict, registries: list[Path]) -> Path | None:
    name = package["name"]
    version = package["version"]
    folder_name = f"{name}-{version}"
    for registry in registries:
        candidate = registry / folder_name
        if candidate.is_dir():
            return candidate
    return None


def legal_readme_is_legal(path: Path, inside_legal_directory: bool = False) -> bool:
    if not LEGAL_README_NAME.match(path.name):
        return False
    if inside_legal_directory:
        return True
    try:
        # README só entra como documento jurídico quando contém uma seção/trecho
        # claramente dedicado a licença, copyright ou avisos de terceiros.
        content = path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return False
    return bool(LEGAL_README_CUES.search(content))


def legal_files(source: Path) -> list[Path]:
    found: list[Path] = []
    legal_dirs = {"licenses", "license", "legal"}
    for child in source.iterdir():
        if child.is_file():
            if LEGAL_NAME.match(child.name) or legal_readme_is_legal(child):
                found.append(child)
        elif child.is_dir() and child.name.lower() in legal_dirs:
            for nested in child.rglob("*"):
                if not nested.is_file():
                    continue
                if LEGAL_NAME.match(nested.name) or legal_readme_is_legal(nested, inside_legal_directory=True):
                    found.append(nested)
    return sorted(set(found), key=lambda path: (path.name.lower(), str(path).lower()))


def write_package_document(source: Path, document: Path, destination_root: Path) -> None:
    """Copy original legal document bytes, retaining its source-relative path/name."""
    relative = document.relative_to(source)
    write_exact(document, destination_root / relative)


def choose_primary(files: list[Path]) -> Path | None:
    if not files:
        return None
    def rank(path: Path) -> tuple[int, str]:
        name = path.name.lower()
        if name == "license" or name == "copying":
            value = 0
        elif name in {"license-mit", "license_mit", "license.mit"}:
            value = 1
        elif name in {"license-apache", "license_apache", "license.apache"}:
            value = 2
        elif name.startswith("license"):
            value = 3
        elif name.startswith("copying"):
            value = 4
        else:
            value = 5
        return value, name
    return sorted(files, key=rank)[0]


def write_exact(source: Path, destination: Path) -> None:
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cargo-home", type=Path, default=Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")))
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    args = parser.parse_args()
    root = args.root.resolve()
    manifest_path = root / "Cargo.toml"
    lock_path = root / "Cargo.lock"
    licenses_dir = root / "LICENSES"
    if not manifest_path.is_file() or not lock_path.is_file():
        print("Erro: Cargo.toml e Cargo.lock são necessários.", file=sys.stderr)
        return 2

    manifest = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
    lock = tomllib.loads(lock_path.read_text(encoding="utf-8"))
    roots = direct_runtime_names(manifest)
    packages = resolve_runtime_closure(lock, roots)
    registries = cargo_source_dirs(args.cargo_home.expanduser())

    by_name: dict[str, list[dict]] = defaultdict(list)
    sources_by_id: dict[tuple[str, str], Path | None] = {}
    for package in packages:
        if package.get("source", "").startswith("registry+"):
            by_name[package["name"]].append(package)
            sources_by_id[(package["name"], package["version"])] = locate_package_source(package, registries)

    missing: list[tuple[str, str, str]] = []
    copied_count = 0
    for name, versions in sorted(by_name.items()):
        found_by_version: dict[str, tuple[Path, list[Path]]] = {}
        for package in versions:
            source = sources_by_id[(name, package["version"])]
            if source is None:
                missing.append((name, package["version"], "pacote-fonte ausente no cache Cargo"))
                continue
            files = legal_files(source)
            if not files:
                missing.append((name, package["version"], "nenhum LICENSE/COPYING/NOTICE no pacote local"))
                continue
            found_by_version[package["version"]] = (source, files)

        # Um arquivo <pacote>.txt por nome. Para versões com textos diferentes,
        # preserva os textos originais em subpastas versionadas e faz do .txt um índice.
        fingerprints = set()
        for _, files in found_by_version.values():
            primary = choose_primary(files)
            if primary:
                fingerprints.add(hashlib.sha256(primary.read_bytes()).hexdigest())
        package_file = licenses_dir / f"{name}.txt"
        if len(found_by_version) == 1 and len(fingerprints) == 1:
            version, (source, files) = next(iter(found_by_version.items()))
            primary = choose_primary(files)
            if primary:
                write_exact(primary, package_file)
                copied_count += 1
            extras = [file for file in files if file != primary]
            for extra in extras:
                write_package_document(source, extra, licenses_dir / name)
                copied_count += 1
        elif found_by_version and len(fingerprints) == 1:
            # A mesma licença primária entre várias versões: copia uma só vez,
            # mantendo notices/documentos adicionais por versão.
            version, (source, files) = sorted(found_by_version.items())[0]
            primary = choose_primary(files)
            if primary:
                write_exact(primary, package_file)
                copied_count += 1
            for version, (version_source, version_files) in sorted(found_by_version.items()):
                primary_for_version = choose_primary(version_files)
                for extra in version_files:
                    if extra == primary_for_version:
                        continue
                    write_package_document(version_source, extra, licenses_dir / name / version)
                    copied_count += 1
        elif found_by_version:
            index_lines = [f"Licenças originais do pacote `{name}`. Consulte os arquivos por versão abaixo.\n"]
            for version, (version_source, version_files) in sorted(found_by_version.items()):
                index_lines.append(f"- `{version}`: `LICENSES/{name}/{version}/`\n")
                for item in version_files:
                    write_package_document(version_source, item, licenses_dir / name / version)
                    copied_count += 1
            package_file.write_text("".join(index_lines), encoding="utf-8")

    missing_path = licenses_dir / "DEPENDENCIAS-NAO-LOCALIZADAS.md"
    header = [
        "# Dependências Cargo sem texto legal localizado no cache local\n\n",
        "Inventário gerado por `tools/audit_licenses.py`, sem acesso à rede. A análise parte das dependências de produção declaradas em `Cargo.toml` e percorre o grafo travado em `Cargo.lock`. O lockfile reúne resoluções de várias plataformas e pode incluir dependências condicionais e dependências de compilação transitivas; valide o conjunto final por target antes de publicar cada instalador.\n\n",
        f"- Dependências diretas de produção: {len(roots)}\n",
        f"- Pacotes de registry alcançados no grafo: {sum(len(v) for v in by_name.values())}\n",
        f"- Pacotes com licença copiada nesta execução: {copied_count}\n",
        f"- Pacotes/versões sem texto legal local: {len(missing)}\n\n",
    ]
    if missing:
        header.append("| Pacote | Versão travada | Motivo |\n|---|---:|---|\n")
        for name, version, reason in missing:
            header.append(f"| `{name}` | `{version}` | {reason} |\n")
    else:
        header.append("Todos os pacotes alcançados possuem pelo menos um arquivo legal no cache local. Revise também dependências de build e bibliotecas do sistema antes de publicar.\n")
    missing_path.write_text("".join(header), encoding="utf-8")

    print(f"Dependências de produção diretas: {len(roots)}")
    print(f"Pacotes/versões no grafo: {sum(len(v) for v in by_name.values())}")
    print(f"Textos/avisos copiados: {copied_count}")
    print(f"Pacotes/versões sem licença local: {len(missing)}")
    print(f"Relatório: {missing_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
