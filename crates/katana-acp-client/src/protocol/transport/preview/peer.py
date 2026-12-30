"""v2 の送受信順と受理・完了の区別を検査する単体試験用の相手。"""
import json
import sys

mode = sys.argv[1]


def send(**row):
    print(json.dumps(dict(jsonrpc='2.0', **row)), flush=True)
    mark("sent")


def update(kind, **data):
    send(method="session/update", params=dict(
        sessionId="s", update=dict(sessionUpdate=kind, **data)))


def permission(key, session):
    send(method="session/request_permission", id=key, params=dict(
        sessionId=session, title="Continue?", options=[
            dict(optionId="once", name="Once", kind="allow_once")]))


for line in sys.stdin:
    msg = json.loads(line)
    received(msg)
    method = msg.get("method")
    params = msg.get("params", {})
    key = msg.get("id")
    if method == "initialize":
        assert params["protocolVersion"] == 2
        if mode == "unknown":
            send(id=key, result=dict(protocolVersion=3))
        elif mode == "v1":
            send(id=key, result=dict(protocolVersion=1, agentCapabilities={}))
        else:
            send(id=key, result=dict(protocolVersion=2, capabilities={},
                                     info=dict(name="peer", version="1")))
    elif method == "session/new":
        assert params["cwd"].startswith("/")
        if mode == "new-error":
            send(id=key, error=dict(code=-32603, message="cannot open session"))
            continue
        if mode == "accept":
            update("state_update", state="idle", stopReason="end_turn")
        send(id=key, result=dict(sessionId="s", configOptions=[], availableCommands=[]))
    elif method == "session/prompt":
        assert params["sessionId"] == "s"
        text = params["prompt"][0]["text"]
        if text == "reject":
            send(id=key, error=dict(code=-32602, message="invalid prompt"))
            continue
        assert text == "日本語"
        update("state_update", state="running")
        if mode == "hold":
            held = key
            continue
        send(id=key, result=dict(messageId="m1"))
        update("user_message_chunk", messageId="m1", content=dict(type="text", text=text))
        permission("outside", "other")
    elif key == "outside":
        assert msg["result"]["outcome"] == dict(outcome="cancelled")
        permission("ask", "s")
    elif method == "session/cancel":
        assert params["sessionId"] == "s"
        if mode == "withdraw":
            send(method="$/cancel_request", params=dict(requestId="ask"))
            continue
        send(id=held, result=dict(messageId="cancelled-message"))
        update("state_update", state="idle", stopReason="cancelled")
    elif key == "ask":
        outcome = msg["result"]["outcome"]
        if mode == "withdraw":
            assert outcome == dict(outcome="cancelled")
            update("state_update", state="idle", stopReason="cancelled")
            continue
        if mode == "accept":
            assert outcome == dict(outcome="selected", optionId="once")
        else:
            assert outcome == dict(outcome="cancelled")
        update("agent_message_chunk", messageId="a1", content=dict(type="text", text="応答"))
        update("state_update", state="idle", stopReason="end_turn")
    elif method == "session/close":
        assert params["sessionId"] == "s"
        if mode == "close-error":
            send(id=key, error=dict(code=-32603, message="cannot close session"))
        else:
            send(id=key, result={})
    else:
        raise ValueError(msg)
