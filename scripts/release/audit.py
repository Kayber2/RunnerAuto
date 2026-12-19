"""Offline verification of locked Rust dependencies, runtime pins and Windows packages."""
import hashlib, json, os, re, struct, subprocess, sys, tomllib
from pathlib import Path

def require(ok, detail):
    if not ok:
        raise SystemExit("INTEGRITY: "+str(detail))

def sha(data):
    return hashlib.sha256(data).hexdigest()

def pe(data):
    require(data[:2]==b'MZ',"DOS")
    p = struct.unpack_from('<I',data,60)[0]
    require(data[p:p+4]==b'PE\0\0',"PE")
    machine = struct.unpack_from('<H',data,p+4)[0]
    header=p+24
    sec=header+(112 if machine==0x8664 else 96)+32
    cert=struct.unpack_from('<II',data,sec)
    return dict(sha256=sha(data),bytes=len(data),machine=hex(machine),certificate_table=bool(all(cert)))

def deps():
    lock=tomllib.loads(Path('Cargo.lock').read_text())
    caches=list((Path(os.getenv('CARGO_HOME', Path.home()/'.cargo'))/'registry/cache').glob('index.crates.io-*'))
    crates={}
    for pkg in lock['package']:
        if 'source' not in pkg:
            require(pkg['name']=='runnerauto',pkg['name'])
            continue
        name=f"{pkg['name']}-{pkg['version']}.crate"
        candidates=[d/name for d in caches if (d/name).is_file()]
        require(candidates and all(sha(p.read_bytes())==pkg.get('checksum') for p in candidates),name)
        crates[name]=pkg['checksum']
    pins={}
    for p in sorted(Path('scripts/runtime-prep').glob('*.ps1')):
        txt=p.read_text(encoding='utf-8-sig')
        entries=re.findall(r"\(New-RuntimeFile '([^']+)' '([a-fA-F0-9]{64})'",txt)
        archives=re.findall(r"ArchiveSha256\s*=\s*'([a-fA-F0-9]{64})'",txt)
        require(len(entries)==txt.count('(New-RuntimeFile ')>0,p)
        require(len(archives)==len(re.findall(r'(?m)^\s*Archive\s*=',txt))>0,p)
        require('Get-VerificationError $archive $runtime.ArchiveSha256' in txt and '$file.Sha256' in txt,p)
        pins[p.name]=dict(script_sha256=sha(p.read_bytes()),declared_files=entries,declared_archives=archives)
    require(len(pins)==4,"SDK manifests")
    collector=pe(Path('tools/PresentMon-2.3.1-x64.exe').read_bytes())
    require(collector['sha256']=='364e5d98d4d134bd54dd25c22ed2ca2f4883f8bc3ed6502bee0c151e3436d30c','PresentMon')
    return dict(crates_verified=crates, runtime_expectations_only=pins, presentmon_verified=collector)

def audit(folder):
    exe=(folder/'RunnerAuto-portable.exe').read_bytes()
    setup=folder/'RunnerAuto-setup-x64.exe'
    app=pe(exe)
    require(app['machine']=='0x8664' and Path('tools/PresentMon-2.3.1-x64.exe').read_bytes() in exe,'portable')
    version=tomllib.loads(Path('Cargo.toml').read_text())['package']['version']
    require(version.encode('utf-16-le') in exe,'version')
    listing=subprocess.check_output(['7z','l','-slt',str(setup)],text=True)
    paths=re.findall(r'^Path = (.+)$',listing,re.M)[1:]
    require('Type = Nsis' in listing and paths.count('runnerauto.exe')==1,'NSIS layout')
    for path in paths:
        require('..' not in Path(path).parts and not Path(path).is_absolute(),path)
        if path.lower().endswith(('.exe','.ps1','.bat','.cmd','.dll','.com','.vbs','.js','.msi','.sys')):
            require(path in ('runnerauto.exe','uninstall.exe','$PLUGINSDIR/System.dll','$PLUGINSDIR/nsDialogs.dll','$PLUGINSDIR/LangDLL.dll'),path)
    embedded=subprocess.check_output(['7z','x','-so',str(setup),'runnerauto.exe'])
    require(exe==embedded,'installed binary differs from portable')
    return dict(version=version,portable=app,setup=pe(setup.read_bytes()),contents=paths,matching_payload=True)

if __name__=='__main__':
    data=deps() if len(sys.argv)==1 else audit(Path(sys.argv[1]))
    print(json.dumps(data,sort_keys=True,indent=2))
