"""実際に渡す単一ファイルが外部モジュールなしで起動することを確かめる。"""

from argparse import Namespace
from contextlib import redirect_stdout
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from image_provenance import PROBE, ROOT, bundle_probe
from tls_case_support import wrapper


class ProbeBundleTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.expected = {
            str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in (PROBE, PROBE.with_name("tls_policy.py"))
        }

    def test_probe_imports_policy_in_isolation(self):
        archive = bundle_probe(self.root, self.expected)
        with zipfile.ZipFile(archive) as bundle:
            self.assertEqual(set(bundle.namelist()), {"__main__.py", "tls_policy.py"})
        result = subprocess.run(
            [sys.executable, "-I", "-B", str(archive), "--help"],
            cwd=self.root, capture_output=True, text=True, check=True,
        )
        self.assertIn("--image-id", result.stdout)
        self.assertIn("--output", result.stdout)
        second = self.root / "second"
        second.mkdir()
        self.assertEqual(archive.read_bytes(), bundle_probe(second, self.expected).read_bytes())

    def test_changed_source_cannot_be_packaged(self):
        for name in self.expected:
            with self.subTest(path=name):
                directory = self.root / Path(name).stem
                directory.mkdir()
                with self.assertRaisesRegex(RuntimeError, "source changed"):
                    bundle_probe(directory, self.expected | {name: "0" * 64})
                self.assertFalse((directory / "tls-probe.pyz").exists())

    def test_failed_inspect_still_persists_matching_receipt(self):
        output = self.root / "inspection"
        failure = subprocess.CompletedProcess([], 1, stdout="", stderr="not found")
        stdout = io.StringIO()
        with (
            patch.object(wrapper, "parse_request", return_value=(Namespace(images=["missing"]), output)),
            patch.object(wrapper, "_source_identity", return_value={"source_sha256": self.expected}),
            patch.object(wrapper, "cleanup_command", return_value=failure),
            patch.object(wrapper.signal, "signal"),
            redirect_stdout(stdout),
        ):
            self.assertEqual(wrapper.main(), 1)
        receipt = json.loads((output / "receipt.json").read_text())
        invocation = json.loads((output / "invocation.json").read_text())
        self.assertEqual(receipt, json.loads(stdout.getvalue()))
        self.assertFalse(receipt["all_images_passed"])
        self.assertEqual(receipt["results"][0]["inspect_exit"], 1)
        for key in ("source_checkout_identity", "probe_sha256", "bundle_sha256"):
            self.assertEqual(receipt[key], invocation[key])
        self.assertEqual(receipt["probe_sha256"], self.expected[str(PROBE.relative_to(ROOT))])
        self.assertEqual(receipt["bundle_sha256"], hashlib.sha256((output / "tls-probe.pyz").read_bytes()).hexdigest())

    def test_modified_bundle_prevents_receipt(self):
        output = self.root / "inspection"

        def replace_bundle(*args, **kwargs):
            (output / "tls-probe.pyz").write_bytes(b"changed")
            return subprocess.CompletedProcess([], 1, stdout="", stderr="not found")

        with (
            patch.object(wrapper, "parse_request", return_value=(Namespace(images=["missing"]), output)),
            patch.object(wrapper, "_source_identity", return_value={"source_sha256": self.expected}),
            patch.object(wrapper, "cleanup_command", side_effect=replace_bundle),
            patch.object(wrapper.signal, "signal"),
            self.assertRaisesRegex(RuntimeError, "probe bundle changed"),
        ):
            wrapper.main()
        self.assertFalse((output / "receipt.json").exists())
