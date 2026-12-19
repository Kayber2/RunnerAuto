"""Package only explicitly named files with deterministic timestamps."""
from pathlib import Path
import os, re, shutil, subprocess, sys, tempfile, tomllib
version=tomllib.loads(Path('Cargo.toml').read_text())['package']['version']
if not re.fullmatch(r'\d+\.\d+\.\d+',version):
    raise SystemExit(version)
out=Path(sys.argv[2]).resolve()
out.mkdir(exist_ok=True,parents=True)
with tempfile.TemporaryDirectory() as tmp:
    t=Path(tmp)
    for name in ['LICENSE','README.md','CHANGELOG.md','SECURITY.md','PRIVACY.md']:
        shutil.copyfile(name,t/name)
    shutil.copyfile(sys.argv[1],t/'RunnerAuto-portable.exe')
    shutil.copyfile('assets/icons/runnerauto.ico',t/'runnerauto.ico')
    (t/'LICENSES').mkdir()
    remove=[]
    for p in sorted(Path('LICENSES').iterdir()):
        if not p.is_file() or p.is_symlink() or not re.fullmatch(r'[\w.-]+\.(txt|md)',p.name,re.I):
            raise SystemExit('Review license path: '+str(p))
        shutil.copyfile(p,t/p)
        remove.append('Delete "$INSTDIR\\LICENSES\\'+p.name+'"')
    (t/'remove-licenses.nsh').write_text('\n'.join(remove)+'\n')
    (t/'setup.nsi').write_text(Path('scripts/release/installer.nsi').read_text().replace('@VERSION@',version))
    epoch=int(os.environ['SOURCE_DATE_EPOCH'])
    for p in t.rglob('*'):
        os.utime(p,(epoch,epoch))
    subprocess.run(['makensis','-NOCONFIG','-V2','setup.nsi'],cwd=t,check=True)
    for name in ('RunnerAuto-setup-x64.exe','RunnerAuto-portable.exe'):
        shutil.copyfile(t/name,out/name)
