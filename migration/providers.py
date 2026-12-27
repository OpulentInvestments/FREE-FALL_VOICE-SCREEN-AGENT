"""The table of the AI providers as Rust: python migration/providers.py ROOT OUT"""

import sys

sys.path.insert(0, sys.argv[1])
from ffdrive import cloud, office  # noqa: E402
from ffdesk_plans import FIRST, HOMES  # noqa: E402


def text(value):
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


out = [
    "//! Written by migration/providers.py from cloud.py, office.py and plans.py. Not to be changed by hand.",
    "",
    "use crate::providers::Provider;",
    "",
    f"pub const PROVIDERS: [Provider; {len(cloud.PROVIDERS)}] = [",
]
for code, one in cloud.PROVIDERS.items():
    out += [
        "    Provider {",
        f"        code: {text(code)},",
        f"        name: {text(one.name)},",
        f"        base: {text(one.base)},",
        f"        protocol: {text(one.protocol)},",
        f"        discovery: {str(one.discovery).lower()},",
        f"        streams: {str(one.streams).lower()},",
        "    },",
    ]
out += ["];", "", "/// The model that is taken when nobody has chosen one.", f"pub const RECOMMENDED: [(&str, &str); {len(cloud.RECOMMENDED)}] = ["]
out += [f"    ({text(code)}, {text(model)})," for code, model in cloud.RECOMMENDED.items()]
out += ["];", "", "/// Faster ways to a model that its provider does not list.", f"pub const ROUTERS: [(&str, &[&str]); {len(cloud.ROUTERS)}] = ["]
out += [f"    ({text(code)}, &[{', '.join(map(text, some))}])," for code, some in cloud.ROUTERS.items()]
out += ["];", "", "/// Dollars for a million tokens: read, read again from its store, written.", f"pub const PRICES: [(&str, [f64; 3]); {len(office.PRICES)}] = ["]
out += [f"    ({text(model)}, [{', '.join(repr(float(one)) for one in prices)}])," for model, prices in office.PRICES.items()]
out += ["];", "", "/// What most people have.", f"pub const FIRST: [&str; {len(FIRST)}] = [{', '.join(map(text, FIRST))}];", "", "/// Model servers on this PC, and where they answer.", f"pub const HOMES: [(&str, u16); {len(HOMES)}] = ["]
out += [f"    ({text(name)}, {port})," for name, port in HOMES]
out += ["];", ""]
open(sys.argv[2], "w", encoding="utf-8", newline="\n").write("\n".join(out))
print(len(cloud.PROVIDERS), "providers")
