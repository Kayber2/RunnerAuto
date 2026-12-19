"""Check semantic profile keys and all three language modules."""
import json,re
from pathlib import Path
root=Path(__file__).resolve().parents[1]
keys=set()
for file in ['src/notifications.rs','src/performance_profiles.rs','src/main.rs','src/home_panels.rs','src/external_quick.rs']:
    keys.update(re.findall(r'"(profile\.[a-z_]+)"',(root/file).read_text(encoding='utf-8')))
assert keys
catalog=json.loads((root/'assets/i18n/catalog.json').read_text(encoding='utf-8'))
for locale in ['pt-BR','en-US','es-ES']:
    module=json.loads((root/'assets/i18n/locales'/locale/'performance_profiles.json').read_text(encoding='utf-8'))
    assert keys==set(module),(locale,sorted(keys-set(module)),sorted(set(module)-keys))
    assert all(v.strip() and v!=k and catalog[locale][k]==v for k,v in module.items()),locale
    print(f'{locale}: {len(keys)} profile keys, no missing or inconsistent entries')
