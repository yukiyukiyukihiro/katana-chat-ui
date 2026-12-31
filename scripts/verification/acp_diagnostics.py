"""Actionsの短い末尾表示から漏れたACP待機情報だけを補う。"""
from collections import deque
import re

MODE = rb"setup|success|auth-error|session-error|probe|disconnect|withdraw|accept|invalid|decline|drop|hold|close-error"
WAIT = (rb"initialize|config|session/new|session/close|session/opened|permission|options|cancel|completion|"
        rb"closed|closed-stream|rejection|reply|disconnect|late prompt rejection|peer exit|withdrawal|"
        rb"prompt receipt|rejected receipt|cancellation receipt|user_message_chunk|agent_message_chunk|state_update")
METHOD = rb"start|initialize|session/(?:new|prompt|set_config_option|cancel|close)|other|sent|exit"
MARK = rb"(?:" + METHOD + rb")@[0-9]{1,16}"
DIAGNOSTIC = re.compile(
    rb"ACP mode=(?:" + MODE + rb") wait=(?:" + WAIT + rb") elapsed_ms=[0-9]{1,16} "
    rb"peer_ms=(?:no-start-marker|progress-unavailable|" + MARK + rb"(?:," + MARK + rb")*)"
    rb"(?: cleanup=Ok\(\(\)\))?"
)


def missing_markers(stream, tail):
    markers = deque(maxlen=12)
    # 長大な1行の途中を診断行の開始と誤認せず、ログ全体をメモリに載せない。
    stream.seek(0)
    start = True
    while chunk := stream.readline(2048):
        end = chunk.endswith(b"\n")
        if start and end and chunk.startswith(b"ACP mode="):
            line = chunk.rstrip(b"\r\n")
            if DIAGNOSTIC.fullmatch(line):
                message = line.decode("ascii")
                if message not in tail:
                    markers.append(message)
        start = end
    return markers
