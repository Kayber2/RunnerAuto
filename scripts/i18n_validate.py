"""Validate modular catalog structure; --strict rejects missing translations."""
import json,pathlib,sys,re,collections
root=pathlib.Path(__file__).resolve().parents[1]/'assets/i18n/locales'
def unique(pairs):
    d={}
    for k,v in pairs:
        if k in d: raise ValueError('Duplicate key: '+k)
        d[k]=v
    return d
def read(p): return json.loads(p.read_text(encoding='utf-8'),object_pairs_hook=unique)
manifest=read(root/'manifest.json'); catalogs={}; errors=[]
for lang in manifest['languages']:
    c=lang['id']; d={}
    for f in lang['files']:
        for k,v in read(root/c/f).items():
            if k in d or not isinstance(v,str) or not v.strip(): errors.append(f'{c}: invalid or duplicate {k}')
            d[k]=v
    catalogs[c]=d
expected={'pt-BR','en-US','es-ES'}
if set(catalogs)!=expected: errors.append('Unexpected locale set')
embedded=read(root.parent/'catalog.json')
if embedded!=catalogs: errors.append('Embedded catalog out of sync; run i18n_sync.py')
source=catalogs['en-US']; missing={}
placeholder=re.compile(r'\{[a-zA-Z_][a-zA-Z_0-9]*\}|\{\}|%[sd]')
for c,d in catalogs.items():
    missing[c]=sorted(set(source)-set(d))
    if set(d)-set(source): errors.append(f'{c}: extra keys')
    for k in set(source)&set(d):
        if collections.Counter(placeholder.findall(source[k]))!=collections.Counter(placeholder.findall(d[k])):
            errors.append(f'{c}: placeholder mismatch {k}')
    print(c,len(d),'entries;',len(missing[c]),'missing')
print('Structural errors:',len(errors)); print('\n'.join(errors))
sys.exit(bool(errors or ('--strict' in sys.argv and any(missing.values()))))
