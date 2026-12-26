"""ACP観測行から機密を保持せず、順序・待ち数だけを記録する純粋tracker。"""

from __future__ import annotations

import json
import threading
import time

from acp_fields import MetadataFields

_MISSING = object()
_DIRECTIONS = {"client_to_agent", "agent_to_client"}


_STOP_REASONS = {"end_turn", "max_tokens", "max_turn_requests", "refusal", "cancelled"}


class MetadataTracker:
    """JSON-RPC metadataだけを保持し、IDや本文は出力しない。"""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._sequence = 0
        self._ordinal = 0
        self._origin_ns: int | None = None
        self._outstanding: dict[tuple[str, str, str | int], int] = {}
        self._events: list[dict[str, object]] = []

    def ingest(
        self,
        direction: str,
        raw_line: str | bytes,
        *,
        monotonic_ns: int | None = None,
    ) -> dict[str, object]:
        """1行を処理して、その行に対応する安全なmetadata eventを返す。"""
        if isinstance(raw_line, bytes):
            raw_bytes = raw_line
            try:
                decoded = raw_line.decode("utf-8")
            except UnicodeDecodeError:
                decoded = None
        else:
            decoded = raw_line
            raw_bytes = raw_line.encode("utf-8", errors="replace")

        with self._lock:
            now_ns = time.monotonic_ns() if monotonic_ns is None else monotonic_ns
            if self._origin_ns is None:
                self._origin_ns = now_ns
            elapsed_ns = max(0, now_ns - self._origin_ns)
            message: object | None = None
            if decoded is not None:
                try:
                    message = json.loads(
                        decoded,
                        object_pairs_hook=MetadataFields._unique_object,
                        parse_constant=MetadataFields._reject_constant,
                    )
                except (ValueError, RecursionError):
                    message = None

            safe_direction = direction if direction in _DIRECTIONS else "other"
            event: dict[str, object] = {
                "direction": safe_direction,
                "elapsed_ns": elapsed_ns,
                "byte_count": len(raw_bytes),
                "kind": "other",
                "status": "other",
            }
            message_object = MetadataFields._mapping(message)
            if message_object is None:
                event["kind"] = "invalid_json"
                self._append(event)
                return dict(event)
            if message_object.get("jsonrpc") != "2.0":
                event["kind"] = "invalid_rpc"
                self._append(event)
                return dict(event)

            method = message_object.get("method")
            request_id = message_object.get("id", _MISSING)
            if method == "session/request_permission" and request_id is not _MISSING:
                id_key = MetadataFields._id_key(request_id)
                if (
                    safe_direction != "agent_to_client"
                    or id_key is None
                    or "result" in message_object
                    or "error" in message_object
                    or not MetadataFields._permission_request_valid(message_object.get("params"))
                ):
                    event["kind"] = "permission_request_invalid"
                else:
                    key = (safe_direction, id_key[0], id_key[1])
                    if key in self._outstanding:
                        event["kind"] = "permission_request_duplicate"
                    else:
                        self._ordinal += 1
                        self._outstanding[key] = self._ordinal
                        event["kind"] = "permission_request"
                        event["status"] = "received"
                        event["request_ordinal"] = self._ordinal
            elif request_id is not _MISSING and "method" not in message_object:
                result = MetadataFields._mapping(message_object.get("result"))
                error = MetadataFields._mapping(message_object.get("error"))
                has_valid_result = "result" in message_object and "error" not in message_object
                has_valid_error = (
                    "error" in message_object
                    and "result" not in message_object
                    and error is not None
                    and isinstance(error.get("code"), int)
                    and not isinstance(error.get("code"), bool)
                    and isinstance(error.get("message"), str)
                )
                if has_valid_result and result is not None and "stopReason" in result:
                    event["kind"] = "prompt_result"
                    event["stop_reason"] = MetadataFields._allowlisted(result.get("stopReason"), _STOP_REASONS)
                elif has_valid_error or (
                    has_valid_result and MetadataFields._response_status(message_object) != "other"
                ):
                    id_key = MetadataFields._id_key(request_id)
                    if safe_direction in _DIRECTIONS and id_key is not None:
                        expected_request_direction = MetadataFields._opposite(safe_direction)
                        key = (expected_request_direction, id_key[0], id_key[1])
                        ordinal = self._outstanding.pop(key, None)
                    else:
                        ordinal = None
                    if ordinal is not None:
                        event["kind"] = "permission_response"
                        event["request_ordinal"] = ordinal
                        event["status"] = MetadataFields._response_status(message_object)
            elif method == "session/prompt":
                event["kind"] = "prompt_request"
            elif method == "session/cancel":
                event["kind"] = "cancel_notification"
            elif method == "session/update":
                event.update(MetadataFields._classify_update(message_object.get("params")))

            self._append(event)
            return dict(event)

    def snapshot(self) -> dict[str, object]:
        """保存可能なイベントと待ち数だけを返す。"""
        with self._lock:
            return {
                "events": [dict(event) for event in self._events],
                "outstanding_count": len(self._outstanding),
                "request_count": self._ordinal,
                "sequence_count": self._sequence,
            }

    def _append(self, event: dict[str, object]) -> None:
        self._sequence += 1
        event["sequence"] = self._sequence
        event["outstanding_count"] = len(self._outstanding)
        self._events.append(event)
