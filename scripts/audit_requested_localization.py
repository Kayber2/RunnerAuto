#!/usr/bin/env python3
"""Check exact translation coverage for requested screens; report unresolved metadata separately.
Use --strict to reject unresolved metadata or --strict-descriptions to reject only
unresolved descriptions and requested screen keys. Technical identifiers are not rewritten.
"""
import argparse, json, re, sys
from pathlib import Path
root=Path(__file__).resolve().parents[1]
cat=json.loads((root/'assets/i18n/catalog.json').read_text(encoding='utf-8'))
locroot=root/'assets/i18n/locales'
manifest=json.loads((locroot/'manifest.json').read_text(encoding='utf-8'))
errors=[]
for lang in manifest['languages']:
    locale=lang['id']; merged={}
    for f in lang['files']:
        for k,v in json.loads((locroot/locale/f).read_text(encoding='utf-8')).items():
            if k in merged: errors.append(f'{locale}: duplicate {k}')
            merged[k]=v
    if merged!=cat[locale]: errors.append(f'{locale}: embedded and modular values differ')
main=(root/'src/main.rs').read_text(encoding='utf-8')
quoted=r'"(?:\\.|[^"\\])*"'
tri=re.compile(r'\b(?:self\.tr|app\.tr|t)\(\s*(?:self\.locale\s*,\s*|locale\s*,\s*)?('+quoted+r')\s*,\s*('+quoted+r')\s*,\s*('+quoted+r')',re.S)
simple=re.compile(r'\b(?:self\.tr_source|i18n::ui_text|i18n::ui_message)\(\s*(?:self\.locale\s*,\s*)?('+quoted+r')')
def keys(s):
    return {json.loads(m.group(2)) for m in tri.finditer(s)} | {json.loads(m.group(1)) for m in simple.finditer(s)}
def section(a,b):
    return main[main.index(a):main.index(b,main.index(a)+len(a))]
areas={'benchmark_dashboard':keys((root/'src/monitor/dashboard.rs').read_text(encoding='utf-8'))|keys((root/'src/monitor/share.rs').read_text(encoding='utf-8')),
       'storage_page':keys((root/'src/storage_page.rs').read_text(encoding='utf-8'))|{'Projects and SDKs','Downloads','Game data','Caches','Logs','Preset backups','Save backups','AppData'},
       'hardware_storage':keys((root/'src/project_usage.rs').read_text(encoding='utf-8')),
       'help':keys(section('    fn draw_help(', '    fn export_diagnostic(')),
       'library':keys(section('    fn draw_installed(', '    fn draw_help('))|keys((root/'src/library_view.rs').read_text(encoding='utf-8'))|keys((root/'src/game_locator.rs').read_text(encoding='utf-8')),
       'preset_editor':keys((root/'src/settings_page.rs').read_text(encoding='utf-8'))|keys(section('    fn draw_shared_native_settings(', '    fn draw_installed(')),
       'notifications':{json.loads(m.group(1)) for m in simple.finditer(main) if 'ui_message' in m.group(0) or 'ui_text' in m.group(0)},
       'filters':{'PC PROFILES','Entry-level','Mid-range','Advanced','High-end','YOUR VRAM','YOUR RAM','ANY','ALL','DATA EVIDENCE','DOCUMENTED HARDWARE PROFILE','RESET ALL','CLOSE FILTERS','Documented profile only means the project published a hardware range; it is not independent validation or a compatibility guarantee. Missing data stays visible; potential pressure does not confirm incompatibility.'}}
areas['performance_monitor'] = keys((root/'src/monitor/ui.rs').read_text(encoding='utf-8'))
# Shared controls and session messages also appear outside the main library view.
areas['automatic_save_backups'] = keys((root/'src/save_monitor.rs').read_text(encoding='utf-8')) | {
    'Starting the game…', 'Checking save backup…', 'Automatic save backup failed', 'Backups removed', 'Skipped or locked'}
areas['library_actions'] = keys((root/'src/library_actions.rs').read_text(encoding='utf-8')) | {
    'Game executable configured for {project}: {path}', 'Game folder configured for {project}: {path}'} | keys(section('    fn configure_engine_game_path(', '    fn start_clear_cache('))
areas['version_history'] = keys((root/'src/rollback.rs').read_text(encoding='utf-8')) | {'Confirm restoration', 'Restore version'}
areas['uninstall'] = keys(section('        if let Some(target) = self.uninstall_dialog', '        // Importação de preset é sempre'))
areas['project_links'] = keys((root/'src/home_panels.rs').read_text(encoding='utf-8').split('pub(super) fn project_links(',1)[1].split('link\n    }',1)[0])
# AppData is a Windows directory name and is intentionally unchanged.
for module in ['library_view','version_panel','install_details','recovery']:
    areas[module]=keys((root/'src'/f'{module}.rs').read_text(encoding='utf-8'))
areas['storage_page'].discard('AppData')
metadata={'description':{},'label':{}}
for p in sorted(list((root/'src').glob('*_catalog.rs'))+[root/'src/game_settings.rs']):
    for line in p.read_text(encoding='utf-8').splitlines():
        for kind,pattern in [('description',r'\b(?:about|description):\s*('+quoted+r')'),('label',r'\blabel:\s*('+quoted+r')')]:
            for m in re.finditer(pattern,line): metadata[kind].setdefault(json.loads(m.group(1)),set()).add(p.name)
report={'locales':list(cat),'areas':{},'metadata':{},'errors':errors}
# Product names and shared technical labels intentionally do not change.
unchanged_labels={'AMD Anti-Lag 2','Gamma','HDR10','NVIDIA Reflex'}
for area,ks in areas.items():
    missing={l:sorted(k for k in ks if k not in d) for l,d in cat.items()}
    report['areas'][area]={'key_count':len(ks),'missing':missing}
    print(area,len(ks),'keys; missing entries:',sum(map(len,missing.values())))
for kind,items in metadata.items():
    missing={l:sorted(k for k in items if k not in d or (d[k]==k and not (kind=='label' and k in unchanged_labels))) for l,d in cat.items() if l not in ('en-US',)}
    report['metadata'][kind]={'unique':len(items),'missing':missing,'sources':{k:sorted(v) for k,v in items.items()}}
    print(kind,len(items),'unique; unresolved entries per non-English locale:',{l:len(v) for l,v in missing.items()})
for l,d in cat.items():
    for k in areas['notifications']:
        if k in d and sorted(re.findall(r'\{\w+\}',k))!=sorted(re.findall(r'\{\w+\}',d[k])): errors.append(f'{l}: placeholder mismatch {k}')
(root/'target/doc-audits').mkdir(parents=True, exist_ok=True)
(root/'target/doc-audits/requested-localization-audit.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print('Catalog errors:',len(errors)); print('\n'.join(errors))
strict='--strict' in sys.argv
strict_descriptions=strict or '--strict-descriptions' in sys.argv
missing_areas=any(v for a in report['areas'].values() for v in a['missing'].values())
missing_descriptions=any(report['metadata']['description']['missing'].values())
missing_labels=any(report['metadata']['label']['missing'].values())
sys.exit(bool(errors or (strict_descriptions and (missing_areas or missing_descriptions)) or (strict and missing_labels)))
