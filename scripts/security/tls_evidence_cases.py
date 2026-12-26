#!/usr/bin/env python3
"""コンテナTLS検査の純粋な分類・受入判定を検証する。"""
from __future__ import annotations

import json
import pathlib
import unittest

from tls_case_support import wrapper

class WrapperEvidenceTests(unittest.TestCase):
    def test_git_routing_environment_is_removed_for_source_identity(self) -> None:
        env = wrapper._git_environment({"GIT_DIR": "/untrusted/other.git", "HOME": "/tmp/home"})
        self.assertNotIn("GIT_DIR", env)
        self.assertEqual("/tmp/home", env["HOME"])
        self.assertEqual("0", env["GIT_OPTIONAL_LOCKS"])

    def test_runtime_prefix_uses_absolute_rtk_and_proxy_when_present(self) -> None:
        prefix = wrapper.runtime_prefix("/opt/homebrew/bin/rtk")
        self.assertEqual(prefix, ["/opt/homebrew/bin/rtk", "proxy", "docker"])
        self.assertTrue(pathlib.Path(prefix[0]).is_absolute())

    def test_runtime_prefix_uses_plain_docker_when_rtk_is_unavailable(self) -> None:
        self.assertEqual(wrapper.runtime_prefix(None), ["docker"])
        self.assertEqual(wrapper.runtime_prefix(""), ["docker"])

    def test_absence_requires_successful_exact_id_query_with_empty_output(self) -> None:
        cid = "a" * 64
        self.assertTrue(wrapper.container_is_absent(0, "", cid))
        self.assertFalse(wrapper.container_is_absent(1, "", cid))
        self.assertFalse(wrapper.container_is_absent(0, cid + "\n", cid))
        self.assertFalse(wrapper.container_is_absent(0, "", "short"))

    def test_cleanup_ownership_requires_exact_id_image_and_both_labels(self) -> None:
        cid = "a" * 64
        image_id = "sha256:" + "b" * 64
        owner = "owner-token"
        run = "run-token"
        record = {
            "Id": cid,
            "Image": image_id,
            "State": {"Running": True},
            "Config": {
                "Labels": {
                    wrapper.OWNER_LABEL: owner,
                    wrapper.RUN_LABEL: run,
                },
            },
        }
        matched, _ = wrapper.owned_container_matches([record], cid, image_id, owner, run)
        self.assertTrue(matched)

        for changed_cid, changed_image, labels in (
            ("c" * 64, image_id, record["Config"]["Labels"]),
            (cid, "sha256:" + "d" * 64, record["Config"]["Labels"]),
            (cid, image_id, {wrapper.OWNER_LABEL: owner, wrapper.RUN_LABEL: "other-run"}),
        ):
            with self.subTest(cid=changed_cid, image=changed_image, labels=labels):
                changed = {**record, "Id": changed_cid, "Image": changed_image,
                           "Config": {"Labels": labels}}
                matched, _ = wrapper.owned_container_matches([changed], cid, image_id, owner, run)
                self.assertFalse(matched)

    def test_image_evidence_discards_non_ssl_environment_values(self) -> None:
        image = {
            "Id": "sha256:" + "a" * 64,
            "Os": "linux",
            "Architecture": "arm64",
            "RepoTags": ["candidate:local"],
            "RootFS": {"Type": "layers", "Layers": []},
            "Config": {"Env": ["TOKEN=do-not-save", "SSL_CERT_FILE=/custom/ca.pem"]},
        }
        saved = wrapper.sanitized_image_record(image)
        self.assertEqual(saved["ssl_env_override_names"], ["SSL_CERT_FILE"])
        self.assertNotIn("Config", saved)
        self.assertNotIn("TOKEN", json_text(saved))


def json_text(value: object) -> str:
    return json.dumps(value)
