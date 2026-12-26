import ast
import json
from pathlib import Path
import threading
import unittest

from acp_metadata import MetadataTracker
from metadata_updates import SessionUpdates
from metadata_order import ResponseOrdering
from metadata_cases import rpc, permission_request


class MetadataTrackerTest(unittest.TestCase):
    def test_duplicate_json_keys_do_not_create_or_resolve_requests(self) -> None:
        tracker = MetadataTracker()
        request = permission_request(1).replace('"id":1', '"id":2,"id":1', 1)
        invalid_request = tracker.ingest("agent_to_client", request)
        self.assertEqual(invalid_request["kind"], "invalid_json")
        self.assertEqual(invalid_request["outstanding_count"], 0)
        tracker.ingest("agent_to_client", permission_request(1))
        invalid_response = tracker.ingest("client_to_agent", (
            '{"jsonrpc":"2.0","id":2,"id":1,'
            '"result":{"outcome":{"outcome":"cancelled"}}}'
        ))
        self.assertEqual(invalid_response["kind"], "invalid_json")
        self.assertEqual(invalid_response["outstanding_count"], 1)

    def test_nonstandard_json_constants_do_not_resolve_request(self) -> None:
        for constant in ("NaN", "Infinity", "-Infinity"):
            with self.subTest(constant_length=len(constant)):
                tracker = MetadataTracker()
                tracker.ingest("agent_to_client", permission_request(1))
                event = tracker.ingest("client_to_agent", (
                    '{"jsonrpc":"2.0","id":1,"result":{"outcome":'
                    '{"outcome":"cancelled"}},"_meta":' + constant + '}'
                ))
                self.assertEqual(event["outstanding_count"], 1)

    def test_request_with_response_fields_is_not_counted(self) -> None:
        for field in ("result", "error"):
            with self.subTest(field=field):
                tracker = MetadataTracker()
                request = json.loads(permission_request(1))
                request[field] = {}
                event = tracker.ingest("agent_to_client", rpc(request))
                self.assertEqual(event["kind"], "permission_request_invalid")
                self.assertEqual(event["outstanding_count"], 0)
                self.assertEqual(tracker.snapshot()["request_count"], 0)

    def test_invalid_rpc_error_does_not_consume_pending_request(self) -> None:
        tracker = MetadataTracker()
        tracker.ingest("agent_to_client", permission_request(1))
        event = tracker.ingest("client_to_agent", rpc({"jsonrpc": "2.0", "id": 1, "error": {}}))
        self.assertEqual(event["kind"], "other")
        self.assertEqual(event["outstanding_count"], 1)

    def test_malformed_outcomes_do_not_consume_pending_request(self) -> None:
        for outcome in (None, "selected", {"outcome": "selected"}, {"outcome": "unknown"}):
            with self.subTest(outcome=outcome):
                tracker = MetadataTracker()
                tracker.ingest("agent_to_client", permission_request(1))
                event = tracker.ingest("client_to_agent", rpc({
                    "jsonrpc": "2.0", "id": 1, "result": {"outcome": outcome},
                }))
                self.assertEqual(event["status"], "other")
                self.assertEqual(event["kind"], "other")
                self.assertEqual(event["outstanding_count"], 1)
                valid = tracker.ingest("client_to_agent", rpc({
                    "jsonrpc": "2.0", "id": 1,
                    "result": {"outcome": {"outcome": "cancelled"}},
                }))
                self.assertEqual(valid["request_ordinal"], 1)
                self.assertEqual(valid["outstanding_count"], 0)

    def test_duplicate_messages_and_typed_ids_do_not_resolve_another_request(self) -> None:
        tracker = MetadataTracker()
        tracker.ingest("agent_to_client", permission_request(1))
        tracker.ingest("agent_to_client", permission_request("1"))
        duplicate = tracker.ingest("agent_to_client", permission_request(1))
        self.assertEqual(duplicate["kind"], "permission_request_duplicate")
        self.assertEqual(duplicate["outstanding_count"], 2)
        self.assertEqual(tracker.snapshot()["request_count"], 2)
        reply = {"jsonrpc": "2.0", "id": 1, "result": {"outcome": {"outcome": "cancelled"}}}
        first = tracker.ingest("client_to_agent", rpc(reply))
        self.assertEqual(first["request_ordinal"], 1)
        duplicate_reply = tracker.ingest("client_to_agent", rpc(reply))
        self.assertEqual(duplicate_reply["outstanding_count"], 1)
        reply["id"] = "1"
        second = tracker.ingest("client_to_agent", rpc(reply))
        self.assertEqual(second["request_ordinal"], 2)
        self.assertEqual(second["outstanding_count"], 0)

    def test_concurrent_permission_pairs_keep_local_ordinals_and_close_independently(self) -> None:
        tracker = MetadataTracker()
        barrier = threading.Barrier(8)

        def worker(index: int) -> None:
            barrier.wait()
            tracker.ingest("agent_to_client", permission_request(index))
            tracker.ingest("client_to_agent", rpc({
                "jsonrpc": "2.0", "id": index,
                "result": {"outcome": {"outcome": "cancelled"}},
            }))

        threads = [threading.Thread(target=worker, args=(i,)) for i in range(8)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        snapshot = tracker.snapshot()
        self.assertEqual(snapshot["request_count"], 8)
        self.assertEqual(snapshot["outstanding_count"], 0)
        self.assertEqual(snapshot["sequence_count"], 16)
        events = snapshot["events"]
        self.assertEqual([event["sequence"] for event in events], list(range(1, 17)))
        elapsed = [event["elapsed_ns"] for event in events]
        self.assertEqual(elapsed, sorted(elapsed))

    def test_invalid_permission_direction_or_shape_is_not_pending(self) -> None:
        tracker = MetadataTracker()
        event = tracker.ingest("client_to_agent", permission_request("SECRET_ID"))
        self.assertEqual(event["kind"], "permission_request_invalid")
        malformed = json.loads(permission_request("SECRET_ID"))
        malformed["params"] = {}
        event = tracker.ingest("agent_to_client", rpc(malformed))
        self.assertEqual(event["kind"], "permission_request_invalid")
        self.assertEqual(tracker.snapshot()["request_count"], 0)
        self.assertEqual(tracker.snapshot()["outstanding_count"], 0)
        self.assertNotIn("SECRET_ID", json.dumps(tracker.snapshot()))

    def test_non_rpc_message_cannot_change_pending_permissions(self) -> None:
        tracker = MetadataTracker()
        invalid_request = json.loads(permission_request("private-id"))
        invalid_request["jsonrpc"] = "1.0"
        event = tracker.ingest("agent_to_client", rpc(invalid_request))
        self.assertEqual(event["kind"], "invalid_rpc")
        self.assertEqual(event["outstanding_count"], 0)
        tracker.ingest("agent_to_client", permission_request("private-id"))
        event = tracker.ingest("client_to_agent", rpc({
            "id": "private-id", "result": {"outcome": {"outcome": "cancelled"}},
        }))
        self.assertEqual(event["kind"], "invalid_rpc")
        self.assertEqual(event["outstanding_count"], 1)

    def test_prompt_and_cancel_have_explicit_phase_markers(self) -> None:
        tracker = MetadataTracker()
        prompt = tracker.ingest("client_to_agent", rpc({
            "jsonrpc": "2.0", "id": "SECRET_ID", "method": "session/prompt",
            "params": {"sessionId": "SECRET_SESSION", "prompt": [
                {"type": "text", "text": "SECRET_PROMPT"},
            ]},
        }))
        cancel = tracker.ingest("client_to_agent", rpc({
            "jsonrpc": "2.0", "method": "session/cancel",
            "params": {"sessionId": "SECRET_SESSION"},
        }))
        self.assertEqual(prompt["kind"], "prompt_request")
        self.assertEqual(cancel["kind"], "cancel_notification")
        for sentinel in ("SECRET_ID", "SECRET_SESSION", "SECRET_PROMPT"):
            self.assertNotIn(sentinel, json.dumps(tracker.snapshot()))

    def test_module_has_no_process_network_or_cli_entrypoint(self) -> None:
        for source in ("acp_metadata.py", "acp_fields.py"):
            self.assert_pure_module(ast.parse(Path(__file__).with_name(source).read_text()))

    def assert_pure_module(self, module: ast.Module) -> None:
        allowed = {"__future__", "json", "threading", "time", "collections.abc", "acp_fields"}
        for node in ast.walk(module):
            if isinstance(node, ast.Import):
                for alias in node.names:
                    self.assertIn(alias.name, allowed)
            elif isinstance(node, ast.ImportFrom):
                self.assertIn(node.module, allowed)
            elif isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
                self.assertNotIn(node.func.id, {"open", "exec", "eval", "__import__", "input"})
            elif isinstance(node, ast.Name):
                self.assertNotEqual(node.id, "__name__")
