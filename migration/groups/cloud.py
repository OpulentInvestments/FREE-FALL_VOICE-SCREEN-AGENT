"""What every provider is asked, and what comes of its answers. Nothing is sent: the answers are invented here."""

import base64
import json
import random

WANTED = {
    "cloud.usage": 900,
    "cloud.finish_reason": 400,
    "cloud.computer_lines": 900,
    "cloud.quota_message": 300,
    "cloud.coordinate_space": 100,
    "cloud.at_home": 100,
    "cloud.valid_model": 100,
    "office.credits": 300,
    "plans.likely": 100,
}


def answers(protocol, said, dice, end=True):
    """The same words as each of them says them."""
    use = {"input_tokens": dice.randint(1, 9000), "output_tokens": dice.randint(1, 900)}
    if protocol in ("responses", "perplexity"):
        parts = [{"type": "output_text", "text": said}]
        use |= {"input_tokens_details": {"cached_tokens": dice.randint(0, 900), "cache_write_tokens": 7}, "output_tokens_details": {"reasoning_tokens": dice.randint(0, 90)}}
        return {"status": "completed" if end else "incomplete", "output": [{"type": "reasoning"}, {"type": "message", "content": parts}], "usage": use}
    if protocol == "messages":
        return {"stop_reason": "end_turn" if end else "max_tokens", "content": [{"type": "text", "text": said}], "usage": {**use, "cache_read_input_tokens": dice.randint(0, 90)}}
    if protocol == "gemini":
        return {"candidates": [{"finishReason": "STOP" if end else "MAX_TOKENS", "content": {"parts": [{"text": "hm", "thought": True}, {"text": said}]}}], "usageMetadata": {"promptTokenCount": 9, "candidatesTokenCount": 3, "thoughtsTokenCount": 2, "cachedContentTokenCount": 1}}
    if protocol == "cohere":
        return {"finish_reason": "COMPLETE" if end else "MAX_TOKENS", "message": {"content": [{"type": "text", "text": said}]}, "usage": {"tokens": use}}
    return {"choices": [{"message": {"content": said}, "finish_reason": "stop" if end else "length"}], "usage": {"prompt_tokens": dice.randint(1, 900), "completion_tokens": 5, "prompt_tokens_details": {"cached_tokens": 3}, "cost": 0.001}}


ACTIONS = [
    {"type": "click", "x": 10.5, "y": 20.4, "button": "left"},
    {"type": "click", "x": 11.5, "y": 20, "button": "right", "keys": ["CTRL", "shift", "ctrl"]},
    {"type": "click", "x": 1, "y": 2, "button": "wheel"},
    {"type": "click", "button": "back"},
    {"type": "click", "button": "forward"},
    {"type": "click", "x": 3, "y": 4},
    {"type": "click", "x": 3},
    {"type": "double_click", "x": 3, "y": 4, "keys": ["option"]},
    {"type": "move", "x": 3.2, "y": 4.9},
    {"type": "drag", "path": [{"x": 1, "y": 2}, {"x": 3.5, "y": 4.5}, [5, 6]]},
    {"type": "drag", "path": []},
    {"type": "drag"},
    {"type": "scroll", "x": 5, "y": 6, "scroll_x": 0, "scroll_y": 350},
    {"type": "scroll", "x": 5, "y": 6, "scroll_y": -9000},
    {"type": "scroll", "x": 5, "y": 6, "scroll_x": -120, "scroll_y": 10},
    {"type": "scroll", "x": 5, "y": 6, "scroll_x": 250},
    {"type": "keypress", "keys": ["CTRL", "ArrowLeft", "cmd", "PgUp", "page_down", "Super", "esc", "x"]},
    {"type": "keypress"},
    {"type": "type", "text": "one\r\ntwo"},
    {"type": "type"},
    {"type": "wait"},
    {"type": "screenshot"},
    {"type": "dance"},
    None,
]


def more(notes):
    from ffdesk import plans
    from ffdrive import cloud, office

    dice = random.Random(21)
    for provider in (*list(dict.keys(cloud.PROVIDERS)), "custom-3"):
        for custom in ("", "https://ai.example.com/v1/", "http://localhost:11434/v1", "http://ai.example.com", "https://x.openai.azure.com/openai/v1", "https://x.openai.azure.com/v1", "https://dashscope-intl.aliyuncs.com/compatible-mode/v1", "https://bedrock-runtime.eu-west-1.amazonaws.com/openai/v1", "https://user@example.com/v1", "https://example.com:443/v1", "https://example.com:8443/v1", "https://example.com/../v1", "https://example.com/v1?a=b", "nonsense", "http://192.168.1.4:8080/v1/", "https://EXAMPLE.com/V1", "https://exa mple.com/v1", "http://localhost:0/v1", "https://example.com:0"):
            try:
                result = cloud.endpoint(provider, custom)
            except cloud.CloudError as error:
                result = {"error": str(error), "code": error.code}
            notes.add("cloud.endpoint", [provider, custom], result)
        for model in ("gpt-6.1-terra", "qwen/qwen3.8-27b", "some/model"):
            cloud.coordinate_space(provider, model)
    for host in ("localhost", "::1", "[::1]", "127.0.0.1", "127.9.9.9", "10.1.2.3", "192.168.0.7", "172.16.0.1", "172.32.0.1", "example.com", "LOCALHOST", "", None, "192.168.0"):
        cloud.at_home(host)
    for model in ("a", "gpt-6.1-terra", "accounts/fireworks/models/x", "bad model", "", None, "-x", "x" * 200, "x" * 201, "qwen3:8b", "a@b"):
        cloud.valid_model(model)

    for status in (200, 301, 400, 401, 402, 403, 404, 418, 429, 500, 503):
        for detail in (b"", b'{"error": {"message": "prompt_cache_options is unknown"}}', b'{"error": {"code": "content_filter"}}', b'{"error": {"message": "Limit reached (TPD): 100"}}', b'{"error": {"details": [{"violations": [{"quotaId": "GenerateRequestsPerDayPerProject-FreeTier", "quotaValue": "20"}]}, {"retryDelay": "37.5s"}]}}', b'{"error": {"details": [{"violations": [{"quotaId": "PerDay", "quotaValue": "x"}]}, {"retryDelay": "7300s"}]}}', b"not json"):
            for after in (None, "5", "300.7", "9000", "soon"):
                e = cloud.refusal(status, detail, after)
                notes.add("cloud.refusal", [status, detail.decode(), after], [str(e), e.code, e.http, e.retry, e.detail])

    for one in ACTIONS:
        cloud.computer_lines([one])
    for _ in range(500):
        cloud.computer_lines([dice.choice(ACTIONS) for _ in range(dice.randint(0, 5))])

    for _ in range(200):
        meters = {name: dice.randint(0, 2_000_000) for name in ("speech", "input", "cached", "output") if dice.random() < 0.7}
        office.credits(meters, dice.choice([cloud.RECOMMENDED["fireworks"], "some-model"]))
    names = ["qwen3-vl:8b", "llama3.2", "gemma-3", "llava:13b", "mistral", "pixtral-12b", "minicpm-v", "omni-7b", "x"]
    for _ in range(60):
        plans.likely(dice.sample(names, dice.randint(0, 6)))

    # ---- questions
    LONG = "Rule. " * 800
    talk = [("user", "Open the mail"), ("assistant", "click Mail #3"), ("user", "Now read it"), ("assistant", "done: It is from Asha")]
    much = [(role, said * 200) for role, said in talk]
    image = b"\xff\xd8" + bytes(range(40))

    def ask(provider, custom, model, instruction, text, replies, kept=False, **how):
        asked = []

        class Line(cloud.Kept if kept else object):
            def __call__(self, base, path, headers, body=None):
                asked.append([base, path, headers, json.loads(json.dumps(body))])
                reply = replies[min(len(asked), len(replies)) - 1]
                if isinstance(reply, int):
                    raise cloud.refusal(reply, b"prompt_cache" if reply == 400 else b"")
                return json.loads(json.dumps(reply))

        client = cloud.Client(provider, custom, transport=Line(), vault=lambda *_: "test-key-123")
        cloud.Client.unsparing.clear()
        try:
            answer, meters = client.generate(model, instruction, text, **how)
            result = {"answer": answer, "meters": meters}
        except cloud.CloudError as error:
            result = {"error": str(error), "code": error.code}
        jpeg = how.pop("jpeg", None)
        case = {"provider": provider, "custom": custom, "model": model, "instruction": instruction, "text": text, "replies": replies, "kept": kept, "jpeg": base64.b64encode(jpeg).decode() if jpeg else None, **how, "history": [list(one) for one in how.get("history", ())]}
        notes.add("cloud.generate", [case], {"asked": asked, **result})

    addresses = {"azure": "https://x.openai.azure.com/openai/v1", "foundry": "https://x.openai.azure.com/openai/v1", "alibaba": "https://dashscope-intl.aliyuncs.com/compatible-mode/v1", "bedrock": "https://bedrock-runtime.eu-west-1.amazonaws.com/openai/v1", "local": "http://localhost:11434/v1", "custom": "https://ai.example.com/v1", "custom-3": "https://ai.example.com/v1"}
    for provider in (*list(dict.keys(cloud.PROVIDERS)), "custom-3"):
        if provider == "freefall":
            continue  # its address stands in a file
        spec, custom = cloud.PROVIDERS[provider], addresses.get(provider, "")
        model = cloud.RECOMMENDED.get(provider, "some-model")
        protocol = spec.protocol
        fine = answers(protocol, "Ready.", dice)
        ask(provider, custom, model, "Be short.", "Hello", [fine])
        ask(provider, custom, model, LONG, "Hello", [fine], kept=True, effort="medium", history=talk)
        ask(provider, custom, model, "Be short.", "Where is it?", [fine], jpeg=image)
        ask(provider, custom, model, "Be short.", "Hello", [answers(protocol, "cut", dice, end=False)])
        ask(provider, custom, model, "Be short.", "Hello", [answers(protocol, "<think>let me see</think>\n\nYes", dice)])
        ask(provider, custom, "bad model", "Be short.", "Hello", [fine])
    for provider in ("fireworks", "openai", "foundry", "groq", "gemini", "anthropic", "openrouter", "azure"):
        spec, custom, model = cloud.PROVIDERS[provider], addresses.get(provider, ""), cloud.RECOMMENDED.get(provider, "luna")
        for effort in (None, "none", "low", "medium", "high", "brief"):
            for kept in (False, True):
                ask(provider, custom, model, "Be short.", "Hello", [answers(spec.protocol, "Ready.", dice)], kept=kept, effort=effort)
        for reply in ({"choices": [{"finish_reason": "content_filter", "message": {"content": ""}}]}, {"candidates": [{"finishReason": "SAFETY"}]}, {"stop_reason": "refusal", "content": []}, {}, {"status": "completed", "output": []}, answers(spec.protocol, "x" * 12001, dice)):
            ask(provider, custom, model, "Be short.", "Hello", [reply])
    for provider in ("openai", "foundry"):
        custom = addresses.get(provider, "")
        done = {"status": "completed", "usage": {"input_tokens": 5}, "output": [{"type": "message", "content": [{"type": "output_text", "text": "now: Save it\ndone: Saved"}]}, {"type": "computer_call", "actions": [ACTIONS[0], ACTIONS[18]], "pending_safety_checks": []}]}
        warned = {"status": "completed", "output": [{"type": "computer_call", "action": ACTIONS[0], "pending_safety_checks": [{"message": "It  may\ntrick you."}]}]}
        for tool in (True, False):
            for effort in (None, "low", "medium", "high", "brief"):
                for history in ((), talk, much):
                    ask(provider, custom, "gpt-6.1-terra", dice.choice([LONG, "Be short."]), "Save", [done], jpeg=dice.choice([None, image]), effort=effort, computer=tool, respond=not tool, history=history)
            ask(provider, custom, "gpt-6.1-terra", LONG, "Save", [warned], computer=tool, respond=not tool)
            ask(provider, custom, "gpt-6.1-terra", LONG, "Save", [400, done], computer=tool, respond=not tool, history=much)
            ask(provider, custom, "gpt-6.1-terra", LONG, "Save", [500], computer=tool, respond=not tool)

    # ---- which models there are
    def find(provider, replies):
        asked = []

        def line(base, path, headers, body=None):
            asked.append(path)
            return replies[min(len(asked), len(replies)) - 1]

        try:
            result = cloud.Client(provider, addresses.get(provider, ""), transport=line, vault=lambda *_: "test-key-123").models()
        except cloud.CloudError as error:
            result = {"error": str(error)}
        notes.add("cloud.models", [provider, addresses.get(provider, ""), replies], {"asked": asked, "found": result})

    plain = {"data": [{"id": "b/two", "context_length": 9, "architecture": {"input_modalities": ["text", "image"]}, "pricing": {"prompt": "1"}}, {"id": "a/one", "input_modalities": ["text"]}, {"id": "bad model"}, "odd", {}]}
    for provider in ("openai", "openrouter", "groq", "deepseek", "custom", "local", "azure"):
        find(provider, [{}, plain] if provider == "openrouter" else [plain])
    find("anthropic", [{"data": [{"id": "claude-a"}], "has_more": True, "last_id": "claude-a"}, {"data": [{"id": "claude-b"}], "has_more": False}])
    find("fireworks", [{"models": [{"name": "accounts/fireworks/models/a", "supportsServerless": True, "contextLength": 5}, {"name": "accounts/fireworks/models/b"}], "nextPageToken": "a b"}, {"models": [{"name": "accounts/fireworks/models/c", "supportsServerless": True}]}])
    find("gemini", [{"models": [{"name": f"models/{one}", "supportedGenerationMethods": ["generateContent"], "inputTokenLimit": 7} for one in ("gemini-helium", "gemini-tts", "nano-banana-2", "gemini-live-x", "text-embedding-1")] + [{"name": "models/x"}]}])
    find("cohere", [{"models": [{"name": "command-a"}, {"name": "old", "is_deprecated": True}], "next_page_token": "n&x"}, {"models": [{"name": "command-b"}]}])
    find("together", [[{"id": "a/chat", "type": "chat"}, {"id": "a/image", "type": "image"}, {"id": "a/any"}]])
    for provider in ("foundry", "perplexity", "vertex", "bedrock", "freefall"):
        if provider != "freefall":
            find(provider, [plain])
    find("groq", [{"data": "odd"}])
