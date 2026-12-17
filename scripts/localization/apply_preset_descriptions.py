#!/usr/bin/env python3
"""Install/verify reviewed, complete preset-description translations. Offline only.

The source inventory is immutable; translations are full phrases, not token substitutions.
Use --write to update embedded and modular catalogs, or run without flags to check them.
"""
import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BASES = ['pt-BR','es-ES']
REGIONAL = {}

def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f'duplicate JSON key: {key}')
        result[key] = value
    return result

def read(path):
    return json.loads(path.read_text(encoding='utf-8'), object_pairs_hook=unique)

def write(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2, sort_keys=True)+'\n', encoding='utf-8')

# Check names and values which must remain usable as written. Numerical formatting
# may use comma for decimals; percentages may be separated from the number by spaces.
TECH = re.compile(r'(?<![A-Za-z0-9_])(?:[A-Za-z0-9_]+\.(?:ini|dll|exe)|LARP_[A-Z_]+(?:=\d+)?|frame_gen=\d+|F[3679]|Alt\+Enter|NVIDIA|AMD|Intel Arc|XeSS|DLSS|DLAA|FSR|DittoSR|MVFG|RCAS|CAS|TAAU|TAA2|FidelityFX|GPU_UPLOAD|NVAPI|MFG-Unlocker|Resizable BAR|BAR1|NVIDIA Image Scaling|Direct3D|D3D12|Streamline|Darner|DualSense|VI-Ultrawide|R2|jaxe|sharpness)(?![A-Za-z0-9_])|xess\\|dlss/|streamline/')
NUM = re.compile(r'(?<![A-Za-z0-9_.])\d+(?:[.,]\d+)*(?:x\d+|x|\s*%|:\d+)?(?![A-Za-z0-9_])')

def tokens(text):
    return set(TECH.findall(text))

def numbers(text):
    return {x.replace(',', '.').replace(' ', '') for x in NUM.findall(text)}

parser=argparse.ArgumentParser()
parser.add_argument('--write', action='store_true')
args=parser.parse_args()
sources=read(HERE/'preset-description-sources.json')
assert len(sources)==127 and len(set(sources))==127
rows={}
for line in (HERE/'preset-phrases.tsv').read_text(encoding='utf-8').splitlines():
    if not line or line.startswith('#'): continue
    idx, *values = line.split('|')
    idx=int(idx)
    assert idx not in rows and len(values)==len(BASES) and all(v.strip() for v in values), f'invalid row {idx}'
    rows[idx]=dict(zip(BASES, values))
assert set(rows)==set(range(len(sources))), 'translation inventory incomplete'
errors=[]
expected={lang:{} for lang in BASES+list(REGIONAL)+['en-US']}
for idx, source in enumerate(sources):
    for lang in BASES:
        value=rows[idx][lang]
        if value==source: errors.append(f'{lang}/{idx}: untranslated')
        missing=tokens(source)-tokens(value)
        if missing: errors.append(f'{lang}/{idx}: technical tokens missing {sorted(missing)}')
        # These three descriptions express the source's words "three quarters" as 75%.
        # The source's "1.0" etc. must not be removed.
        missing_num=numbers(source)-numbers(value)
        if missing_num: errors.append(f'{lang}/{idx}: numeric tokens missing {sorted(missing_num)}')
        expected[lang][source]=value
    expected['en-US'][source]=source
    for lang, base in REGIONAL.items(): expected[lang][source]=expected[base][source]
if errors:
    raise SystemExit('\n'.join(errors))
cat_path=ROOT/'assets/i18n/catalog.json'
cat=read(cat_path)
locroot=ROOT/'assets/i18n/locales'
manifest=read(locroot/'manifest.json')
assert set(cat)==set(expected)=={l['id'] for l in manifest['languages']}
for info in manifest['languages']:
    lang=info['id']; files={f:read(locroot/lang/f) for f in info['files']}
    merged={}
    owners={}
    for f, entries in files.items():
        for key,value in entries.items():
            assert key not in merged, f'{lang}: duplicate {key}'
            merged[key]=value
            owners[key]=f
    assert merged==cat[lang], f'{lang}: preexisting catalogs differ'
    for key,value in expected[lang].items():
        if args.write:
            files[owners.get(key,'settings_page.json')][key]=value
            cat[lang][key]=value
        elif cat[lang].get(key)!=value:
            errors.append(f'{lang}: missing or changed preset description: {key}')
    if args.write:
        for f, entries in files.items(): write(locroot/lang/f,entries)
if args.write: write(cat_path,cat)
if errors: raise SystemExit('\n'.join(errors))
print(f'{len(sources)} descriptions x {len(expected)} locales = {len(sources)*len(expected)} catalog values; exact translations, technical tokens and modular/embedded equality OK.')
