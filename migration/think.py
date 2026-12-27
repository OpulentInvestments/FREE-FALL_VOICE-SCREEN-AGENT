"""What the live Python app asks the AI, and in which order: the questions of a task process go through its plan, through the real Codex and its bridge, to a
server that only exists here, on this PC, and has its answers written down beforehand.

    python -B migration/think.py ROOT > migration/fixtures/thinker.json

ROOT is the folder of the Python app. Needs PySide6 and Codex. No real server is asked, and nothing costs anything.
"""

import base64
import json
import sys
import threading
import time
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from types import SimpleNamespace as NS

ROOT = sys.argv[1]
sys.path[:0] = [ROOT, str(Path(__file__).resolve().parent)]
sys.stdout.reconfigure(encoding="utf-8", newline="\n")

from thinking import SKILL, scenes  # noqa: E402


class Server(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self):
        self.asked, self.answers = [], []
        super().__init__(("127.0.0.1", 0), Answer)
        threading.Thread(target=self.serve_forever, daemon=True).start()


class Answer(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.asked.append(dict(path=self.path, body=body))
        answer = self.server.answers.pop(0) if self.server.answers else "stuck: nothing more"
        if isinstance(answer, dict):
            time.sleep(answer.get("after", 0))
        status, text = (answer.get("status", 200), answer.get("text", "")) if isinstance(answer, dict) else (200, answer)
        if status != 200:
            data, kind = json.dumps(dict(error=dict(message=text))).encode(), "application/json"
        elif body.get("stream"):
            words = [text[n : n + 9] for n in range(0, len(text), 9)]
            events = [dict(choices=[dict(delta=dict(content=one), finish_reason=None)]) for one in words]
            events += [dict(choices=[dict(delta={}, finish_reason="stop")]), dict(choices=[], usage=dict(prompt_tokens=50, completion_tokens=7))]
            data = "".join(f"data: {json.dumps(one)}\n\n" for one in events).encode() + b"data: [DONE]\n\n"
            kind = "text/event-stream"
        else:
            data = json.dumps(dict(choices=[dict(message=dict(content=text), finish_reason="stop")], usage=dict(prompt_tokens=50, completion_tokens=7))).encode()
            kind = "application/json"
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def told(body):
    """A request without what is long: of a picture and of a guide only the checksum."""
    if isinstance(body, dict):
        return {k: told(v) for k, v in body.items()}
    if isinstance(body, list):
        return [told(v) for v in body]
    if isinstance(body, str) and body.startswith("data:image/jpeg;base64,"):
        return f"picture {zlib.crc32(base64.b64decode(body[23:]))}"
    if isinstance(body, str) and len(body) > 2000:
        return f"{body[:80]} … {len(body)} letters, {zlib.crc32(body.encode())}"
    return body


def main():
    from ffdesk import codex, common, plan
    from ffdrive import reading

    server = Server()
    folder = Path(ROOT) / "skills" / "tea"
    out = []
    for scene in scenes():
        plan.reading.able = lambda yes=scene.get("quick", False): yes
        if scene.get("skill"):
            folder.mkdir(parents=True, exist_ok=True)
            (folder / "SKILL.md").write_text(SKILL, "utf-8")
        elif (folder / "SKILL.md").exists():
            (folder / "SKILL.md").unlink()
        server.asked.clear()
        server.answers[:] = scene["answers"]
        usual = dict(
            cloud_provider="local", cloud_models=dict(local="model-1"), cloud_endpoints=dict(local=f"http://127.0.0.1:{server.server_port}/v1"),
            reflexes=scene.get("quick", False),
        )  # fmt: skip
        s = dict(usual, **scene.get("set", {}))
        sent, used, logs = [], [], []
        desk = NS(
            s=s, plan=NS(eyes=True), log=lambda text, logs=logs: logs.append(text), task="the task",
            record_cloud_usage=lambda meters, used=used: used.append(meters),
            journal=NS(answered=lambda *a: None),
            send=lambda line, sent=sent: sent.append(line),
        )  # fmt: skip
        model = plan.Model(desk)
        agent = codex.Agent(desk, model)
        me = NS(
            d=desk, model=model, agent=agent, GUIDES=plan.Plan.GUIDES, eyes=True, handed=None,
            landed=NS(emit=lambda then, result, error: then(result, error)),
        )  # fmt: skip
        me.hand = lambda task, reply, since, me=me: plan.Plan.hand(me, task, reply, since)
        jobs = []

        def job(work, then, jobs=jobs):
            def run():
                try:
                    result, error = work(), None
                except Exception as problem:
                    result, error = None, problem
                then(result, error)

            jobs.append(threading.Thread(target=run))
            jobs[-1].start()

        me.job = job
        log = []
        for step in scene["steps"]:
            before, asked = len(sent), len(server.asked)
            if "asks" in step:
                for n, e in enumerate(step["asks"]):
                    if n:
                        time.sleep(step["apart"])
                    plan.Plan.advise(me, dict(e))
                for one in jobs:
                    one.join()
                jobs.clear()
            elif "over" in step:
                agent.over(step["over"])
                time.sleep(0.1)
                with agent.turns:
                    pass
            elif "set" in step:
                s.update(step["set"])
            replies = [one for one in sent[before:] if one["cmd"] == "reply"]
            log.append(dict(asked=told(server.asked[asked:]), replies=sorted(replies, key=lambda one: one["id"])))
        agent.close()
        out.append(dict(title=scene["title"], scene=scene, log=log, logs=logs))
        print(scene["title"], "->", [[one["text"] or one["error"] for one in step["replies"]] for step in log], logs, file=sys.stderr)
    print(json.dumps(out, ensure_ascii=False, indent=1))


main()
