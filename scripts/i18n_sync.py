"""Regenerate the embedded-catalog source from the three authoritative modular locales."""
import json
from pathlib import Path
root=Path(__file__).resolve().parents[1]/'assets/i18n'
def unique(pairs):
    result={}
    for key,value in pairs:
        if key in result: raise ValueError(f'duplicate key: {key}')
        result[key]=value
    return result
def read(p): return json.loads(p.read_text(encoding='utf-8'), object_pairs_hook=unique)
manifest=read(root/'locales/manifest.json'); catalog={}
for info in manifest['languages']:
    code=info['id']; merged={}
    for f in info['files']:
        for k,v in read(root/'locales'/code/f).items():
            if k in merged or not isinstance(v,str) or not v.strip(): raise ValueError(f'{code}: invalid or duplicate {k}')
            merged[k]=v
    catalog[code]=merged
assert set(catalog)=={'pt-BR','en-US','es-ES'}
assert all(set(d)==set(catalog['en-US']) for d in catalog.values()), 'locale key sets differ'
(root/'catalog.json').write_text(json.dumps(catalog,ensure_ascii=False,indent=2,sort_keys=True)+'\n',encoding='utf-8')
print('Synchronized:', {k:len(v) for k,v in catalog.items()})
