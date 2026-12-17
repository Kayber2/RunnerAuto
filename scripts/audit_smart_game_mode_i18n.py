"""Verify all Smart Game Mode semantic keys in the three active locales."""
import json
import re
from pathlib import Path
root = Path(__file__).resolve().parents[1]
keys = set(re.findall(r'"(game_mode\.[a-z_]+)"', (root/'src/main.rs').read_text(encoding='utf-8')))
assert keys
catalog = json.loads((root/'assets/i18n/catalog.json').read_text(encoding='utf-8'))
for code in ('pt-BR', 'en-US', 'es-ES'):
    module = json.loads((root/'assets/i18n/locales'/code/'smart_game_mode.json').read_text(encoding='utf-8'))
    assert keys == set(module), (code, keys-set(module), set(module)-keys)
    assert all(v.strip() and v != k and catalog[code][k] == v for k,v in module.items()), code
    print(f'{code}: {len(keys)} Smart Game Mode keys verified')
