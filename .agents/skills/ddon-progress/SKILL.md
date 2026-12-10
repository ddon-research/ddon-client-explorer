---
name: ddon-progress
description: Print the product's progress and the specs' process (packages, spend, efficiency, context, code lines, plus Antigravity theoretical spend) as markdown tables.
disable-model-invocation: true
---

Run the following two commands via `run_command`:

```text
C:/ddon-dwarf-reconstructor-rust/target/tools/bin/ddon-harness-orchestration.exe progress
python -X utf8 -I C:/ddon-dwarf-reconstructor-rust/.agents/scripts/agy_telemetry.py --markdown
```

Their stdout is GitHub markdown: print both outputs verbatim, one after the other, with nothing before or after them. Do not wrap them in a code block.
