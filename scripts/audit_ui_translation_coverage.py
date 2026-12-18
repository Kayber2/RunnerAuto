#!/usr/bin/env python3
"""Audit RunnerAuto's locale catalogs and locate UI text outside the standard tr() flow.

The report is intentionally conservative: it separates translatable UI text from
technical identifiers and records known gaps instead of claiming full localization.
"""
from __future__ import annotations
import collections
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "assets/i18n/catalog.json"
LOCALE_ROOT = ROOT / "assets/i18n/locales"
LOCALES = ["pt-BR", "en-US", "es-ES"]
STRING = r'"(?:\\.|[^"\\])*"'
TR_PATTERN = re.compile(r'\b(?:self\.)?tr\(\s*(?:[\w:.]+\s*,\s*)?(' + STRING + r')\s*,\s*(' + STRING + r')\s*,\s*(' + STRING + r')', re.S)
FIELD_PATTERN = re.compile(r'\b(?:about|description):\s*(' + STRING + r')')


def decode(raw: str) -> str:
    return json.loads(raw)


def load_catalogs() -> dict[str, dict[str, str]]:
    return json.loads(CATALOG.read_text(encoding="utf-8"))


def descriptions() -> list[dict]:
    rows = []
    for path in sorted(list((ROOT / "src").glob("*_catalog.rs")) + [ROOT / "src/game_settings.rs"]):
        for line_no, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            match = FIELD_PATTERN.search(line)
            if match:
                rows.append({"text": decode(match.group(1)), "file": path.relative_to(ROOT).as_posix(), "line": line_no})
    return rows


def notification_backlog() -> list[dict]:
    rows = []
    source = (ROOT / "src/main.rs").read_text(encoding="utf-8").splitlines()
    for index, line in enumerate(source):
        if "notifications.push(" not in line:
            continue
        block = "\n".join(source[index:index + 5])
        # Calls already resolved through tr(), or messages emitted from a translated status,
        # are not classified as raw strings. Variable messages are marked for manual tracing.
        if "self.tr(" in block or "self.status.clone()" in block:
            continue
        literal = re.search(r'(?:format!\(|notifications\.push\([^,]+,\s*)"((?:\\.|[^"\\])*)"', block)
        if literal:
            rows.append({"line": index + 1, "source": decode('"' + literal.group(1) + '"'), "code": line.strip()})
        else:
            rows.append({"line": index + 1, "source": "<dynamic message; trace producer>", "code": line.strip()})
    return rows


def main() -> int:
    catalogs = load_catalogs()
    source_keys: dict[str, tuple[str, str]] = {}
    owners: dict[str, set[str]] = collections.defaultdict(set)
    for path in sorted((ROOT / "src").rglob("*.rs")):
        if path.name == "i18n.rs":
            continue
        data = path.read_text(encoding="utf-8")
        for match in TR_PATTERN.finditer(data):
            try:
                pt, en, es = map(decode, match.groups())
            except json.JSONDecodeError:
                continue
            source_keys[en] = (pt, es)
            owners[en].add(path.stem)

    locale_gaps = {}
    for locale in LOCALES:
        entries = catalogs.get(locale, {})
        normalized = {key.casefold() for key in entries}
        locale_gaps[locale] = sorted(key for key in source_keys if key.casefold() not in normalized)

    manifest = json.loads((LOCALE_ROOT / "manifest.json").read_text(encoding="utf-8"))
    modular_counts = {}
    modular_gaps = {}
    embedded_modular_mismatches = {}
    for lang in manifest["languages"]:
        locale = lang["id"]
        merged = {}
        for filename in lang["files"]:
            merged.update(json.loads((LOCALE_ROOT / locale / filename).read_text(encoding="utf-8")))
        modular_counts[locale] = len(merged)
        normalized = {key.casefold() for key in merged}
        modular_gaps[locale] = sorted(key for key in source_keys if key.casefold() not in normalized)
        embedded = catalogs.get(locale, {})
        missing_in_embedded = sorted(key for key in merged if key not in embedded)
        missing_in_modular = sorted(key for key in embedded if key not in merged)
        embedded_modular_mismatches[locale] = {
            "missing_in_embedded": missing_in_embedded,
            "missing_in_modular": missing_in_modular,
        }

    desc_rows = descriptions()
    desc_unique = sorted({row["text"] for row in desc_rows})
    desc_sources = collections.defaultdict(list)
    for row in desc_rows:
        desc_sources[row["text"]].append({"file": row["file"], "line": row["line"]})

    label_rows = []
    for path in sorted((ROOT / "src").glob("*_catalog.rs")):
        for line_no, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            match = re.search(r'\blabel:\s*(' + STRING + r')', line)
            if match:
                label_rows.append({"label": decode(match.group(1)), "file": path.relative_to(ROOT).as_posix(), "line": line_no})

    notif = notification_backlog()
    migration_report = json.loads((ROOT / "assets/i18n/migration-report.json").read_text(encoding="utf-8"))
    report = {
        "locale_count": len(catalogs),
        "locales": LOCALES,
        "tr_source_key_count": len(source_keys),
        "tr_catalog_missing": {locale: len(gaps) for locale, gaps in locale_gaps.items()},
        "embedded_modular_key_mismatches": {locale: len(row["missing_in_embedded"]) + len(row["missing_in_modular"]) for locale, row in embedded_modular_mismatches.items()},
        "source_translation_conflicts": len(migration_report.get("conflicts", [])),
        "modular_catalog_entry_count": modular_counts,
        "modular_catalog_missing": {locale: len(gaps) for locale, gaps in modular_gaps.items()},
        "metadata_label_occurrences": len(label_rows),
        "metadata_unique_labels": len({row["label"] for row in label_rows}),
        "long_description_occurrences": len(desc_rows),
        "long_description_unique": len(desc_unique),
        "long_descriptions_with_exact_translation": {
            locale: sum(1 for text in desc_unique if text.casefold() in {k.casefold() for k in catalogs.get(locale, {})})
            for locale in LOCALES
        },
        "raw_notification_candidates": len(notif),
        "raw_notification_candidate_lines": [row["line"] for row in notif],
    }
    out = ROOT / "assets/i18n/ui-audit-report.json"
    out.write_text(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")

    (ROOT / "target/doc-audits").mkdir(parents=True, exist_ok=True)
    inv = ROOT / "target/doc-audits/untranslated-description-inventory.md"
    lines = ["# Inventário de descrições longas ainda sem tradução integral", "",
             f"A varredura encontrou **{len(desc_rows)} ocorrências** e **{len(desc_unique)} descrições únicas** em metadados de opções. "
             "Elas são descrições técnicas completas (`about`/`description`) e não rótulos curtos.", "",
             "No código atual, textos sem correspondência integral permanecem no idioma original, sem tradução palavra por palavra. "
             "Essas descrições ainda precisam de tradução editorial completa.", ""]
    for i, text in enumerate(desc_unique, 1):
        refs = ", ".join(f"`{x['file']}:{x['line']}`" for x in desc_sources[text])
        lines.extend([f"## {i:03d}. {text}", "", f"Origem: {refs}", ""])
    inv.write_text("\n".join(lines), encoding="utf-8")

    notif_doc = ROOT / "target/doc-audits/notification-localization-backlog.md"
    nlines = ["# Auditoria das notificações", "",
              "Mensagens resolvidas por `self.tr()` não são listadas. As entradas abaixo ainda são candidatas a localização ou dependem de rastrear a mensagem dinâmica que as produz.", "",
              f"Itens encontrados: **{len(notif)}**.", ""]
    for row in notif:
        nlines.append(f"- `src/main.rs:{row['line']}` — {row['source']}")
    notif_doc.write_text("\n".join(nlines) + "\n", encoding="utf-8")

    print(json.dumps(report, ensure_ascii=False, indent=2))
    if (any(any(gaps) for gaps in locale_gaps.values())
            or any(any(gaps) for gaps in modular_gaps.values())
            or any(value for value in report["embedded_modular_key_mismatches"].values())):
        return 1
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
