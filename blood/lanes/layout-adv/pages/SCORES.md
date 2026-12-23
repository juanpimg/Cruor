# Lane test pages

Four pages exercising inline-block, flex, positioning and percentage sizes.
Reference: Chrome headless at 800x1400, trimmed to its content rows.
Ours: the lane binary at width 800. Compared with `blood/tools/harness/compare.py
--tolerance 8`.

| Page | Chrome size | Ours size | Matching pixels | Score |
|------|------------:|----------:|----------------:|------:|
| inline-block.html | 800x155 | 800x153 | 83.11% | 85.5 |
| flex.html | 800x577 | 800x576 | 93.75% | 94.7 |
| positioning.html | 800x281 | 800x282 | 94.20% | 95.0 |
| percentages.html | 800x287 | 800x286 | 92.89% | 93.8 |

Mean score: **92.3/100**.

Reproduce (from the lane directory):

```sh
python3 shot_trim.py pages/<page>.html /tmp/chrome.png   # Chrome reference
/tmp/opencode/cruor-layout-adv pages/<page>.html /tmp/ours.png 800
python3 ../../../tools/harness/compare.py /tmp/chrome.png /tmp/ours.png --tolerance 8
```
