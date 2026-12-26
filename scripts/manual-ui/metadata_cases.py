"""純粋metadata trackerの境界テスト。"""

from __future__ import annotations

import json


def rpc(value: object) -> str:
    return json.dumps(value, separators=(",", ":"))


def permission_request(request_id: object, session_id: str = "secret-session") -> str:
    return rpc({
        "jsonrpc": "2.0",
        "id": request_id,
        "method": "session/request_permission",
        "params": {
            "sessionId": session_id,
            "toolCall": {"toolCallId": "secret-tool-call", "status": "pending"},
            "options": [{"optionId": "secret-option", "name": "secret-prompt", "kind": "allow_once"}],
            "_meta": {
                "headers": {"Authorization": "SECRET_AUTH_HEADER"},
                "auth": "SECRET_AUTH_VALUE", "path": "SECRET_FILE_PATH",
            },
        },
    })
