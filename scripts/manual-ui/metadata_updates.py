import json
import unittest

from acp_metadata import MetadataTracker
from metadata_cases import rpc, permission_request


class SessionUpdates(unittest.TestCase):
    def test_acp_36_nested_session_updates_are_classified(self) -> None:
        tracker = MetadataTracker()
        agent_message = tracker.ingest(
            "agent_to_client",
            rpc({
                "jsonrpc": "2.0",
                "method": "session/update",
                "params": {"sessionId": "secret-session", "update": {
                    "sessionUpdate": "agent_message_chunk",
                    "content": {"type": "text", "text": "SECRET_MESSAGE"},
                }},
            }),
            monotonic_ns=1,
        )
        agent_thought = tracker.ingest(
            "agent_to_client",
            rpc({
                "jsonrpc": "2.0",
                "method": "session/update",
                "params": {"sessionId": "secret-session", "update": {
                    "sessionUpdate": "agent_thought_chunk",
                    "content": {"type": "text", "text": "SECRET_THOUGHT"},
                }},
            }),
            monotonic_ns=2,
        )
        tool_call = tracker.ingest(
            "agent_to_client",
            rpc({
                "jsonrpc": "2.0",
                "method": "session/update",
                "params": {"sessionId": "secret-session", "update": {
                    "sessionUpdate": "tool_call",
                    "toolCallId": "secret-tool-id",
                    "status": "in_progress",
                    "title": "SECRET_TITLE",
                }},
            }),
            monotonic_ns=3,
        )
        tool_update = tracker.ingest(
            "agent_to_client",
            rpc({
                "jsonrpc": "2.0",
                "method": "session/update",
                "params": {"sessionId": "secret-session", "update": {
                    "sessionUpdate": "tool_call_update",
                    "toolCallId": "secret-tool-id",
                    "status": "completed",
                    "rawOutput": "SECRET_OUTPUT",
                }},
            }),
            monotonic_ns=4,
        )
        self.assertEqual(agent_message["kind"], "agent_message")
        self.assertEqual(agent_thought["kind"], "agent_thought")
        self.assertEqual(tool_call["status"], "in_progress")
        self.assertEqual(tool_update["status"], "completed")
        serialized = json.dumps(tracker.snapshot())
        for sentinel in ("SECRET_MESSAGE", "SECRET_THOUGHT", "secret-session", "secret-tool-id", "SECRET_TITLE", "SECRET_OUTPUT"):
            self.assertNotIn(sentinel, serialized)

    def test_prompt_and_other_rpc_responses_are_not_permission_responses(self) -> None:
        tracker = MetadataTracker()
        pending = tracker.ingest("agent_to_client", permission_request("permission-id"), monotonic_ns=1)
        initialize = tracker.ingest(
            "agent_to_client",
            rpc({"jsonrpc": "2.0", "id": "init-id", "result": {"protocolVersion": 1}}),
            monotonic_ns=2,
        )
        new_session = tracker.ingest(
            "agent_to_client",
            rpc({"jsonrpc": "2.0", "id": "new-session-id", "result": {"sessionId": "secret-session"}}),
            monotonic_ns=3,
        )
        prompt = tracker.ingest(
            "agent_to_client",
            rpc({"jsonrpc": "2.0", "id": "prompt-id", "result": {"stopReason": "end_turn"}}),
            monotonic_ns=4,
        )
        self.assertEqual(pending["kind"], "permission_request")
        self.assertEqual(initialize["kind"], "other")
        self.assertEqual(new_session["kind"], "other")
        self.assertEqual(prompt["kind"], "prompt_result")
        self.assertEqual(prompt["stop_reason"], "end_turn")
        self.assertEqual(tracker.snapshot()["outstanding_count"], 1)

    def test_id_only_invalid_object_does_not_consume_pending_permission(self) -> None:
        tracker = MetadataTracker()
        tracker.ingest("agent_to_client", permission_request("still-pending"), monotonic_ns=1)
        malformed_response = tracker.ingest(
            "client_to_agent", rpc({"jsonrpc": "2.0", "id": "still-pending"}), monotonic_ns=2
        )
        self.assertEqual(malformed_response["kind"], "other")
        self.assertEqual(tracker.snapshot()["outstanding_count"], 1)

    def test_multiple_requests_match_out_of_order_and_track_counts(self) -> None:
        tracker = MetadataTracker()
        first = tracker.ingest("agent_to_client", permission_request("private-1"), monotonic_ns=20)
        second = tracker.ingest("agent_to_client", permission_request("private-2"), monotonic_ns=30)
        self.assertEqual((first["request_ordinal"], second["request_ordinal"]), (1, 2))
        self.assertEqual(second["outstanding_count"], 2)

        response = tracker.ingest(
            "client_to_agent",
            rpc({"jsonrpc": "2.0", "id": "private-2", "result": {"outcome": {"outcome": "selected", "optionId": "private-option"}}}),
            monotonic_ns=40,
        )
        self.assertEqual((response["request_ordinal"], response["status"]), (2, "selected"))
        self.assertEqual(response["outstanding_count"], 1)
        self.assertEqual(tracker.snapshot()["outstanding_count"], 1)
        serialized = json.dumps(tracker.snapshot())
        for sentinel in (
            "private-1", "private-2", "private-option", "secret-session", "secret-prompt", "secret-option",
            "SECRET_AUTH_HEADER", "SECRET_AUTH_VALUE", "SECRET_FILE_PATH",
        ):
            self.assertNotIn(sentinel, serialized)
