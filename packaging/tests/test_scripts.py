"""Script-level tests of the package commands against stub tools (no cargo, no network).

Each test copies the real `package-*.sh` and `package-env.sh` into a throwaway tree whose collector
and fetch tools are stubs, so the scripts' own logic (the lock, the job cap, the cleanup trap) runs.
"""
import fcntl
import os
import shutil
import stat
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

PACKAGING = Path(__file__).resolve().parents[1]

CARGO_STUB = """#!/bin/bash
echo "jobs=${CARGO_BUILD_JOBS:-unset}" >> "$STUB_LOG"
t=
while [ $# -gt 0 ]; do [ "$1" = --target ] && t=$2; shift; done
mkdir -p "target/$t/release"
echo exe > "target/$t/release/focus-stacker"
echo exe > "target/$t/release/focus-stacker.exe"
"""
OK_PY = "import sys\\nsys.exit(0)\\n"
FAIL_PY = "import sys\\nprint('stub collector: unresolved', file=sys.stderr)\\nsys.exit(1)\\n"


def script(path, body):
    path.write_text(body)
    path.chmod(path.stat().st_mode | stat.S_IEXEC)


class PackageScriptTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.tree = self.tmp / "tree"
        (self.tree / "packaging").mkdir(parents=True)
        for f in ("package-linux.sh", "package-windows.sh", "package-env.sh"):
            shutil.copy(PACKAGING / f, self.tree / "packaging" / f)
        (self.tree / "Cargo.toml").write_text('[workspace.package]\nversion = "9.9.9"\n')
        (self.tree / "README.md").write_text("## System requirements\nx\n## Licence\ny\n")
        bin_ = self.tmp / "bin"
        bin_.mkdir()
        script(bin_ / "cargo", CARGO_STUB)
        script(bin_ / "strip", "#!/bin/sh\nexit 0\n")
        script(bin_ / "x86_64-w64-mingw32ucrt-strip", "#!/bin/sh\nexit 0\n")
        self.log = self.tmp / "stub.log"
        self.home = self.tmp / "home"
        self.home.mkdir()
        self.env = dict(os.environ, PATH=f"{bin_}:{os.environ['PATH']}", STUB_LOG=str(self.log),
                        HOME=str(self.home), FOCUS_STACKER_CACHE=str(self.tmp / "cache"))
        for k in ("FOCUS_STACKER_PACKAGE_LOCK", "CARGO_BUILD_JOBS"):
            self.env.pop(k, None)
        # Collectors and fetchers fail or succeed as stubs; the failing one is the first step past the build.
        for tool in ("msys2_fetch.py", "vendor.py"):
            (self.tree / "packaging" / tool).write_text(OK_PY.replace("\\n", "\n"))
        for tool in ("so_collect.py", "dll_collect.py"):
            (self.tree / "packaging" / tool).write_text(FAIL_PY.replace("\\n", "\n"))

    def run_script(self, name, **extra):
        return subprocess.Popen(["bash", str(self.tree / "packaging" / name)], cwd=self.tree,
                                env=dict(self.env, **extra), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)

    def finish(self, proc):
        out, _ = proc.communicate(timeout=60)
        return out

    def test_failed_collector_leaves_no_artifact_in_dist(self):
        """PKG-18 / PKG-24: a collector that fails leaves no tar.gz or zip in dist/, and no staging folder."""
        for script_name, artifact, stage in (
                ("package-linux.sh", "focus-stacker-9.9.9-linux-x86_64.tar.gz", "package-linux"),
                ("package-windows.sh", "focus-stacker-9.9.9-windows-x86_64.zip", "package-windows")):
            dist = self.tree / "dist"
            dist.mkdir(exist_ok=True)
            (dist / artifact).write_text("stale from an earlier run")
            proc = self.run_script(script_name)
            out = self.finish(proc)
            self.assertNotEqual(proc.returncode, 0, out)
            self.assertIn("unresolved", out)
            self.assertEqual(sorted(p.name for p in dist.iterdir()), [], script_name)
            self.assertFalse((self.tree / "target" / stage / "focus-stacker-9.9.9").exists(), script_name)

    def test_second_package_command_waits_on_the_lock(self):
        lock = self.tmp / "pkg.lock"
        with open(lock, "w") as held:
            fcntl.flock(held, fcntl.LOCK_EX)
            proc = self.run_script("package-linux.sh", FOCUS_STACKER_PACKAGE_LOCK=str(lock))
            time.sleep(1.0)
            self.assertIsNone(proc.poll(), "the command must wait while the lock is held")
            self.assertFalse(self.log.exists(), "no compiler step may run while the lock is held")
        out = self.finish(proc)
        self.assertTrue(self.log.exists(), out)

    def test_default_lock_file_is_taken_under_home_cache(self):
        proc = self.run_script("package-windows.sh")
        self.finish(proc)
        self.assertTrue((self.home / ".cache/focus-stacker-package.lock").exists())

    def test_cargo_jobs_default_to_one_and_the_callers_value_wins(self):
        self.finish(self.run_script("package-linux.sh"))
        self.assertIn("jobs=1", self.log.read_text())
        self.log.unlink()
        self.finish(self.run_script("package-linux.sh", CARGO_BUILD_JOBS="2"))
        self.assertIn("jobs=2", self.log.read_text())
        self.assertNotIn("jobs=1", self.log.read_text())


if __name__ == "__main__":
    unittest.main()
