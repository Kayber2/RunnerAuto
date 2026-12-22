#!/usr/bin/env python3
"""Offline regression for the installation shell script (no upstream execution)."""
import os
import pathlib
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().with_name("pengvin-linux.sh")

RAD = r'''#!/bin/bash
case "$1:$2" in
self:--did) echo did:test ;;
node:status)
    [[ -f "$MOCK/node-started" ]] || exit 1
    if [[ ! -f "$MOCK/probed" ]]; then touch "$MOCK/probed"; exit 1; fi
    echo ready ;;
node:start) touch "$MOCK/node-started" ;;
node:connect) exit 1 ;;
clone:*)
    dest="${@: -1}"
    echo "$dest" >> "$MOCK/attempts"
    mkdir "$dest" || exit 20
    touch "$dest/partial"
    if [[ "$dest" == PengVIn-attempt-3 && "$FAIL_ALL" == 0 ]]; then
        printf '#!/bin/bash\necho "   Compiling mock-test"\n' > "$dest/install.sh"
        exit 0
    fi
    exit 1 ;;
*) exit 99 ;;
esac
'''

class Retry(unittest.TestCase):
    def run_installer(self, fail_all):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            work = root / "work"
            work.mkdir()
            tools = root / "bin"
            tools.mkdir()
            for name, body in {"rad": RAD, "distrobox": "#!/bin/bash\nexit 0\n",
                               "sleep": "#!/bin/bash\nexit 0\n"}.items():
                path = tools / name
                path.write_text(body)
                path.chmod(0o755)
            env = dict(os.environ, HOME=td, RAD_HOME=str(root / ".radicle"),
                       MOCK=td, FAIL_ALL=str(int(fail_all)),
                       PATH=f"{tools}:{os.environ['PATH']}")
            out = subprocess.run(["bash", str(SCRIPT), str(root), str(work)],
                                 env=env, capture_output=True, text=True, timeout=15)
            self.assertEqual((root / "attempts").read_text().splitlines(),
                             [f"PengVIn-attempt-{n}" for n in (1, 2, 3)])
            self.assertTrue((root / "probed").exists())
            self.assertTrue((work / "PengVIn-attempt-1/partial").exists())
            if fail_all:
                self.assertEqual(out.returncode, 14, out.stderr)
                self.assertNotIn("build", out.stdout.splitlines())
            else:
                self.assertEqual(out.returncode, 0, out.stderr)
                self.assertIn("cargo:mock-test", out.stdout.splitlines())
                self.assertIn("verify", out.stdout.splitlines())
            self.assertIn("attempt 3/3", out.stderr)

    def test_partial_clone_retries_and_builds(self):
        self.run_installer(False)

    def test_all_fail_and_no_build(self):
        self.run_installer(True)

if __name__ == "__main__":
    unittest.main()
