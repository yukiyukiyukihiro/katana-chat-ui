"""ACP の受信データを許可されたメタデータに変換する純粋関数。"""

from __future__ import annotations

from collections.abc import Mapping


_TOOL_STATUSES = {"pending", "in_progress", "completed", "failed"}


class MetadataFields:
    @staticmethod
    def _unique_object(pairs: list[tuple[str, object]]) -> dict[str, object]:
        result: dict[str, object] = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("Duplicate JSON key")
            result[key] = value
        return result

    @staticmethod
    def _reject_constant(value: str) -> None:
        raise ValueError("Nonstandard JSON constant")

    @staticmethod
    def _mapping(value: object) -> Mapping[str, object] | None:
        return value if isinstance(value, Mapping) else None

    @classmethod
    def _permission_request_valid(cls, params: object) -> bool:
        request = cls._mapping(params)
        if request is None or not isinstance(request.get("sessionId"), str):
            return False
        tool_call = cls._mapping(request.get("toolCall"))
        options = request.get("options")
        if tool_call is None or not isinstance(tool_call.get("toolCallId"), str):
            return False
        if not isinstance(options, list):
            return False
        for value in options:
            option = cls._mapping(value)
            if (
                option is None
                or not isinstance(option.get("optionId"), str)
                or not isinstance(option.get("name"), str)
                or cls._allowlisted(
                    option.get("kind"), {"allow_once", "allow_always", "reject_once", "reject_always"}
                ) == "other"
            ):
                return False
        return True

    @staticmethod
    def _id_key(value: object) -> tuple[str, str | int] | None:
        if isinstance(value, str):
            return ("str", value)
        if isinstance(value, int) and not isinstance(value, bool):
            return ("int", value)
        return None

    @staticmethod
    def _opposite(direction: str) -> str:
        return "agent_to_client" if direction == "client_to_agent" else "client_to_agent"

    @staticmethod
    def _allowlisted(value: object, allowed: set[str]) -> str:
        return value if isinstance(value, str) and value in allowed else "other"

    @classmethod
    def _response_status(cls, message: Mapping[str, object]) -> str:
        if "error" in message:
            return "rpcerror"
        result = cls._mapping(message.get("result"))
        if result is None:
            return "other"
        outcome = cls._mapping(result.get("outcome"))
        if outcome is None:
            return "other"
        if outcome.get("outcome") == "selected" and isinstance(outcome.get("optionId"), str):
            return "selected"
        return "cancelled" if outcome.get("outcome") == "cancelled" else "other"

    @classmethod
    def _classify_update(cls, params: object) -> dict[str, object]:
        notification = cls._mapping(params)
        update = cls._mapping(notification.get("update")) if notification is not None else None
        if update is None:
            return {"kind": "other", "status": "other"}
        update_kind = update.get("sessionUpdate")
        if update_kind == "agent_message_chunk":
            return {"kind": "agent_message", "status": "other"}
        if update_kind == "agent_thought_chunk":
            return {"kind": "agent_thought", "status": "other"}
        if update_kind == "tool_call":
            return {"kind": "tool_call", "status": cls._allowlisted(update.get("status"), _TOOL_STATUSES)}
        if update_kind == "tool_call_update":
            return {"kind": "tool_call", "status": cls._allowlisted(update.get("status"), _TOOL_STATUSES)}
        return {"kind": "other", "status": "other"}
