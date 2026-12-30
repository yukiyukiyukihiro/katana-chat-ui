"""Real Cargo regression case kept in the aggregate guard test entry."""

import os
import subprocess
import sys
import tempfile
from pathlib import Path

from test_cargo_guard_support import CargoGuardFixture, GUARD, ROOT


class CargoGuardIntegrationTests(CargoGuardFixture):
    def test_acp_peers_use_the_running_interpreter_without_developer_tool_lookup(self) -> None:
        name = "KCU_ACP_TEST_PYTHON"
        inherited = {name: "/usr/bin/python3"}
        for operation in ("test", "llvm-cov"):
            env = GUARD.test_environment(["cargo", operation, "--workspace"], inherited, "darwin")
            self.assertEqual(str(Path(sys.executable).resolve()), env[name])
            # 開発ツールの探索が壊れていても、既に使用中の Python は起動できる。
            probe = subprocess.run(
                [env[name], "-I", "-S", "-c", "import json, pathlib; print('ready')"],
                env=dict(os.environ, DEVELOPER_DIR=str(self.fixture / "missing")),
                text=True, capture_output=True, timeout=5, check=True,
            )
            self.assertEqual("ready", probe.stdout.strip())
        self.assertEqual({name: "/usr/bin/python3"}, inherited)
        self.assertEqual(inherited, GUARD.test_environment(["cargo", "build"], inherited, "darwin"))
        self.assertEqual(inherited, GUARD.test_environment(["cargo", "test"], inherited, "linux"))

    def test_real_cargo_target_initialization_regression(self) -> None:
        log_path = ROOT / "tmp/maintenance/cargo-guard-integration.log"
        log_path.parent.mkdir(parents=True, exist_ok=True)
        # 正式検査では一時パッケージも親の Cargo workspace 配下に作られる。
        with (
            tempfile.TemporaryDirectory(dir=log_path.parent) as nested,
            log_path.open("w", encoding="utf-8") as log,
        ):
            result = subprocess.run(
                [sys.executable, str(ROOT / "scripts/maintenance/test-cargo-guard-integration.py")],
                cwd=ROOT, env=dict(os.environ, TMPDIR=nested), stdout=log, stderr=subprocess.STDOUT, check=False,
            )
        self.assertEqual(0, result.returncode, f"see {log_path}")
