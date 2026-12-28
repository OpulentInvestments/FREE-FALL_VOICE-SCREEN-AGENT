# Evidence for the macOS patch set (PR #3482)

Each file answers one bullet of the pr-quality checklist.

| File | What it shows | How it was made |
| --- | --- | --- |
| `before-confirm-card.webp` | The unpatched 0.3.2 app: `cmd+q` waits on an orange "press cmd+q / in N s / Cancel Now" countdown card. | Screenshot of the stock bundle app during a drive run. |
| `after-conversation-log.webp` | The patched app on the same machine: the task runs with no confirm card and the conversation log column stays on screen (bottom left). | Screenshot after the patch build. |
| `demo-quit.mov` | 14 s screen recording of the patched app running "退出夸克网盘": the overlay pill drives the task, the log column accumulates entries, Quark closes without a Now card. | `screencapture -V 14` while a run task was sent over the control socket; `demo-frame.png` is a frame at t=7 s. |
| `tests-main-fail.txt` | `pytest tests/test_macos_patches.py` on upstream `main`: 5/5 fail (no confirm_closes, no quit verb, no tool_call cleanup). | `PYTHONPATH=<main>/src pytest tests/test_macos_patches.py`. |
| `tests-pr-pass.txt` | Same file on this branch: 5/5 pass. | `pytest tests/test_macos_patches.py` in the patched tree. |
| `e2e-main.txt` | `scripts/e2e_suite.py --agent scripted --check` on main: 100/100, step latency p50 1.2 ms p95 104.7 ms. | Run in a worktree of upstream main. |
| `e2e-pr.txt` | Same suite on this branch: 94/100, p50 0.6 ms p95 103.2 ms. The 6 diffs are main-only features absent from the v0.3.2 base (still-stuck detector, confirm re-ask), not regressions. | Same command, patched tree. |
| `latency.txt` | `scripts/latency_bench.py --compare mac-patches`: compare check PASS; launch-to-ready 82–90 ms (this checkout) vs 116–124 ms (recorded baseline). | Run from the main worktree with the branch as baseline. |

Repro (from the repository root):

```sh
make venv && .venv/bin/python -m pytest tests/test_macos_patches.py -v
.venv/bin/python scripts/e2e_suite.py --agent scripted --check --src src
.venv/bin/python scripts/latency_bench.py --baseline mac-patches
.venv/bin/python scripts/latency_bench.py --compare mac-patches
```
