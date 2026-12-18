"""Check the actual embedded install overlay catalog, including dynamic templates."""
import json
import re
from pathlib import Path

root = Path(__file__).resolve().parents[1]
assets = root / 'assets/i18n'
catalog = json.loads((assets / 'catalog.json').read_text(encoding='utf-8'))
manifest = json.loads((assets / 'locales/manifest.json').read_text(encoding='utf-8'))
keys = [
    'Install processing', 'Installing', 'STEP IN PROGRESS',
    'Download progress: {percent}%', 'Current step: {step}',
    'Checking installation destination', 'Package download', 'SHA-256 integrity',
    'Package extraction', 'Engine files', 'Runtime: {component}',
    'Preparing version', 'Activating version', 'Finalizing installation',
    'SHA-256 verification failed. Installation aborted.',
    'The selected destination failed the space/permission pre-check.',
    'Installation did not finish.',
    'The package was not installed. Check free space and your connection, then try again.',
    'Installation finished', 'Engine installation finished',
    'The external engine installation did not finish.',
    'The engine installation or registration did not complete. See the technical details below.',
]
keys = list(dict.fromkeys(keys + ['Installation destination', 'Update destination', 'Reinstallation destination', 'Version destination', 'Confirm uninstall', 'Confirm unlink', 'Install', 'Update', 'Reinstall', 'Install version', 'Uninstall', 'Unlink', 'Install processing', 'Update processing', 'Reinstallation in progress', 'Version installation', 'Uninstall in progress', 'Unlink in progress', 'Installing', 'Updating', 'Reinstalling', 'Installing version', 'Uninstalling', 'Unlinking', 'Installation finished', 'Update finished', 'Reinstallation finished', 'Version installed', 'Uninstall finished', 'Project unlinked', 'Installation did not finish.', 'Update failed.', 'Reinstallation failed.', 'Version installation failed.', 'Uninstall failed.', 'Unlink failed.', 'Installation canceled.', 'Update canceled.', 'Reinstallation canceled.', 'Version installation canceled.', 'Uninstall canceled.', 'Unlink canceled.', 'Checking update destination', 'Checking reinstallation destination', 'Finalizing update', 'Finalizing reinstallation']))
keys = list(dict.fromkeys(keys + ['Version history', 'Restore version', 'Version restoration', 'Restoring', 'Version restored.', 'Version restoration failed.', 'Restoration canceled.', 'Checking local version', 'Preparing local files', 'Preserving current data', 'Activating selected version', 'Saving version selection']))
assert set(catalog) == {"pt-BR", "en-US", "es-ES"}
assert set(catalog) == {entry['id'] for entry in manifest['languages']}
for entry in manifest['languages']:
    lang = entry['id']
    merged = {}
    for filename in entry['files']:
        data = json.loads((assets / 'locales' / lang / filename).read_text(encoding='utf-8'))
        assert not (merged.keys() & data.keys()), (lang, filename, 'duplicate key')
        merged.update(data)
    for key in keys:
        value = catalog[lang][key]
        assert value.strip() and merged[key] == value, (lang, key, 'missing or inconsistent')
        assert sorted(re.findall(r'\{\w+\}', value)) == sorted(re.findall(r'\{\w+\}', key)), (lang, key, 'placeholder mismatch')
        if lang not in ('en-US',):
            assert value.casefold() != key.casefold(), (lang, key, 'untranslated UI text')
        for marker, sample in (('{step}', 'STEP'), ('{percent}', '42'), ('{component}', 'Direct3D 12 Agility SDK (621)')):
            if marker in key:
                assert sample in value.replace(marker, sample)
    print(f'{lang}: {len(keys)} localized installation messages verified')
main = (root / 'src/main.rs').read_text(encoding='utf-8')
overlay = main.split('fn draw_install_overlay(', 1)[1].split('/// Painel de diagnóstico:', 1)[0]
assert 'self.tr(' not in overlay and 'self.tr_source(' not in overlay
assert 'installation_text(self.locale' in overlay
assert 'self.operation.stage(self.locale, label, false)' in overlay
assert 'self.operation.ongoing(self.locale)' in overlay
assert 'self.operation.processing(self.locale)' in overlay
assert 'label.format_label(locale, false)' in (root / 'src/operation.rs').read_text(encoding='utf-8')
assert 'InstallStep(InstallStage, bool)' in main
assert not re.search(r'install_step\((?:&)?tx,\s*"', main)
print(f'PASS: {len(catalog)} locales x {len(keys)} messages; embedded/modular consistency and modal routing.')
