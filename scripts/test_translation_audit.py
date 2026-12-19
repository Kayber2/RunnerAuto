"""Regression tests for the localization audit, isolated from the working tree."""
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class AuditRegression(unittest.TestCase):
    def test_rejects_raw_notification_and_conflicting_copy(self):
        source = Path(__file__).resolve().parents[1]
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            for folder in ("src", "assets/i18n"):
                shutil.copytree(source / folder, root / folder)
            script = Path("scripts/audit_ui_translation_coverage.py")
            (root / "scripts").mkdir()
            shutil.copy2(source / script, root / script)
            cmd = [sys.executable, str(root / script)]
            subprocess.run(cmd, check=True, stdout=subprocess.PIPE)
            with (root / "src/main.rs").open("a", encoding="utf-8") as f:
                f.write("""
impl RunnerAutoApp {
    fn regression_sample(&mut self) {
        self.notifications
            .push(NotificationKind::Warning, "Raw warning");
        self.tr("Incorrect", "Installed", "Instalado");
    }
}
""")
            result = subprocess.run(cmd, stdout=subprocess.PIPE)
            self.assertNotEqual(result.returncode, 0)
            report = json.loads(result.stdout)
            self.assertEqual(report["source_translation_conflicts"], 1)
            self.assertEqual(report["raw_notification_candidates"], 1)


if __name__ == "__main__":
    unittest.main()
