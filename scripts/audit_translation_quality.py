"""Read-only localization quality audit for all RunnerAuto locales.

Checks runtime-embedded catalogs, placeholder consistency, suspicious source
fallbacks, and strings from code which may bypass the translation layer.
"""
import collections
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[1]
CAT = json.loads((ROOT / 'assets/i18n/catalog.json').read_text(encoding='utf-8'))
SOURCE = CAT['en-US']
PLACEHOLDER = re.compile(r'\{[a-zA-Z_][a-zA-Z_0-9]*\}|\{\}|%[sd]')
report = {'locale_count': len(CAT), 'locales': {}, 'untranslated_runtime_strings': []}
for locale, values in CAT.items():
    missing = sorted(set(SOURCE) - set(values))
    mismatches = []
    unchanged = []
    for key, source in SOURCE.items():
        value = values.get(key)
        if value is None:
            continue
        if collections.Counter(PLACEHOLDER.findall(source)) != collections.Counter(PLACEHOLDER.findall(value)):
            mismatches.append(key)
        if locale not in ('en-US',) and value == source and len(source) >= 18 and re.search('[A-Za-z]{4}', source):
            unchanged.append(key)
    report['locales'][locale] = {'missing_keys': missing, 'placeholder_mismatches': mismatches, 'english_source_fallback_candidates': unchanged}
# Focus on notifications emitted with literal strings rather than self.tr().
main = (ROOT / 'src/main.rs').read_text(encoding='utf-8')
for i, line in enumerate(main.splitlines(), 1):
    if ('notify(' in line or 'notification' in line.lower()) and ('format!(' in line or 'to_string()' in line):
        report['untranslated_runtime_strings'].append({'line': i, 'sample': line.strip()[:160]})
out = ROOT / 'target/doc-audits/translation-quality-report.json'
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print('Audited', len(CAT), 'locales')
for locale, r in report['locales'].items():
    print(f'{locale:8} missing={len(r["missing_keys"]):3} placeholders={len(r["placeholder_mismatches"]):3} english_candidates={len(r["english_source_fallback_candidates"]):3}')
print('Runtime notification candidates:', len(report['untranslated_runtime_strings']))
print('Report:', out)
raise SystemExit(any(x['missing_keys'] or x['placeholder_mismatches'] for x in report['locales'].values()))
