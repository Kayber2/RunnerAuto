"""Check every docking UI key against the three authoritative locale modules."""
import json
import re
from pathlib import Path
root = Path(__file__).resolve().parents[1]
keys = set()
for f in [root/'src/edge_docking.rs', root/'src/main.rs']:
    keys.update(re.findall(r'"(dock\.[a-z_]+)"', f.read_text(encoding='utf-8')))
assert keys, 'Docking UI has no localization keys'
cat=json.loads((root/'assets/i18n/catalog.json').read_text(encoding='utf-8'))
for locale in ['pt-BR','en-US','es-ES']:
    module=json.loads((root/'assets/i18n/locales'/locale/'edge_docking.json').read_text(encoding='utf-8'))
    assert set(module)==keys, (locale, sorted(keys-set(module)), sorted(set(module)-keys))
    assert all(isinstance(v,str) and v.strip() and v!=k and cat[locale][k]==v for k,v in module.items()), locale
    print(f'{locale}: {len(keys)} docking keys, no missing or inconsistent entries')
