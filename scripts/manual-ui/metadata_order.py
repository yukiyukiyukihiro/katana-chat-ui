import json
import threading
import unittest

from acp_metadata import MetadataTracker
from metadata_cases import rpc, permission_request


class ResponseOrdering(unittest.TestCase):
    def test_cancel_and_rpc_error_are_terminal_categories(self) -> None:
        tracker = MetadataTracker()
        tracker.ingest("agent_to_client", permission_request(1), monotonic_ns=1)
        cancelled = tracker.ingest(
            "client_to_agent",
            rpc({"jsonrpc": "2.0", "id": 1, "result": {"outcome": {"outcome": "cancelled"}}}),
            monotonic_ns=2,
        )
        tracker.ingest("agent_to_client", permission_request(2), monotonic_ns=3)
        errored = tracker.ingest(
            "client_to_agent",
            rpc({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "secret-error"}}),
            monotonic_ns=4,
        )
        self.assertEqual(cancelled["status"], "cancelled")
        self.assertEqual(errored["status"], "rpcerror")
        self.assertEqual(tracker.snapshot()["outstanding_count"], 0)

    def test_unknown_id_and_wrong_direction_do_not_close_request(self) -> None:
        tracker = MetadataTracker()
        tracker.ingest("agent_to_client", permission_request("private-id"), monotonic_ns=1)
        unmatched = tracker.ingest(
            "client_to_agent", rpc({"jsonrpc": "2.0", "id": "unknown-id", "result": {"outcome": {"outcome": "cancelled"}}}), monotonic_ns=2
        )
        wrong_way = tracker.ingest(
            "agent_to_client", rpc({"jsonrpc": "2.0", "id": "private-id", "result": {"outcome": {"outcome": "cancelled"}}}), monotonic_ns=3
        )
        self.assertEqual(unmatched["kind"], "other")
        self.assertEqual(wrong_way["kind"], "other")
        self.assertEqual(tracker.snapshot()["outstanding_count"], 1)

    def test_invalid_json_and_unknown_values_are_sanitized(self) -> None:
        tracker = MetadataTracker()
        invalid = tracker.ingest("client_to_agent", b"{not-json private-marker", monotonic_ns=10)
        unknown = tracker.ingest(
            "agent_to_client",
            rpc({"jsonrpc": "2.0", "method": "secret-method", "params": {"stopReason": "secret-reason"}}),
            monotonic_ns=11,
        )
        prompt = tracker.ingest(
            "agent_to_client",
            rpc({"jsonrpc": "2.0", "id": "secret-prompt-id", "result": {"stopReason": "secret-stop"}}),
            monotonic_ns=12,
        )
        self.assertEqual(invalid["kind"], "invalid_json")
        self.assertEqual(unknown["kind"], "other")
        self.assertEqual(prompt["stop_reason"], "other")
        serialized = json.dumps(tracker.snapshot(), ensure_ascii=False)
        for sentinel in ("private-marker", "secret-method", "secret-reason", "secret-stop"):
            self.assertNotIn(sentinel, serialized)

    def test_tool_status_and_message_emit_metadata_only(self) -> None:
        tracker = MetadataTracker()
        message = rpc({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": {"sessionId": "secret-session", "update": {
                "sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "SECRET_BODY"},
            }},
        })
        tool = rpc({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": {"sessionId": "secret-session", "update": {
                "sessionUpdate": "tool_call", "toolCallId": "secret-tool-id", "status": "completed",
                "rawInput": {"path": "SECRET_PATH"},
            }},
        })
        unknown_status = rpc({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": {"sessionId": "secret-session", "update": {
                "sessionUpdate": "tool_call_update", "status": "SECRET_STATUS",
            }},
        })
        message_event = tracker.ingest("agent_to_client", message, monotonic_ns=5)
        tool_event = tracker.ingest("agent_to_client", tool, monotonic_ns=6)
        unknown_event = tracker.ingest("agent_to_client", unknown_status, monotonic_ns=7)
        self.assertEqual(message_event["kind"], "agent_message")
        self.assertEqual(message_event["byte_count"], len(message.encode()))
        self.assertEqual(tool_event["status"], "completed")
        self.assertEqual(unknown_event["status"], "other")
        serialized = json.dumps(tracker.snapshot())
        for sentinel in ("SECRET_BODY", "SECRET_PATH", "SECRET_STATUS"):
            self.assertNotIn(sentinel, serialized)

    def test_tool_call_alone_is_not_a_permission_wait(self) -> None:
        tracker = MetadataTracker()
        event = tracker.ingest(
            "agent_to_client",
            rpc({"jsonrpc": "2.0", "method": "session/update", "params": {
                "sessionId": "secret-session", "update": {
                    "sessionUpdate": "tool_call", "status": "in_progress",
                },
            }}),
            monotonic_ns=8,
        )
        self.assertEqual(event["kind"], "tool_call")
        self.assertEqual(event["outstanding_count"], 0)

    def test_sequence_and_monotonic_elapsed_are_local(self) -> None:
        tracker = MetadataTracker()
        one = tracker.ingest("client_to_agent", "{}", monotonic_ns=100)
        two = tracker.ingest("client_to_agent", "{}", monotonic_ns=155)
        self.assertEqual((one["sequence"], two["sequence"]), (1, 2))
        self.assertEqual((one["elapsed_ns"], two["elapsed_ns"]), (0, 55))

    def test_concurrent_updates_are_serialized(self) -> None:
        tracker = MetadataTracker()
        barrier = threading.Barrier(8)

        def worker(index: int) -> None:
            barrier.wait()
            tracker.ingest("agent_to_client", rpc({"jsonrpc": "2.0", "method": "other"}), monotonic_ns=100 + index)

        threads = [threading.Thread(target=worker, args=(index,)) for index in range(8)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()
        snapshot = tracker.snapshot()
        self.assertEqual(snapshot["sequence_count"], 8)
        self.assertEqual(sorted(event["sequence"] for event in snapshot["events"]), list(range(1, 9)))
