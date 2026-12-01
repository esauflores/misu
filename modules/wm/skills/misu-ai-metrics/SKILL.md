---
name: misu-ai-metrics
description: Read how Misu is doing right now (frame pacing, wm and bar CPU and memory, system load, temperature, battery and power draw, GPU, top processes, session errors) as JSON with misu-ai-metrics. Use whenever a question or a change touches Misu's speed, smoothness, power or health, before and after the change.
---

# Misu's metrics

`misu-ai-metrics` prints one JSON snapshot of the running session. A
snapshot changes nothing, so take one as often as you need. It only reads
wm's frame stats (`wm msg stats peek`) and never starts them over.

```sh
misu-ai-metrics                    # everything, CPU sampled over 1 s
misu-ai-metrics wm system          # just these sections
misu-ai-metrics top --sample 3     # a longer sample for steadier CPU figures
```

| Section | What's in it |
|---|---|
| `wm` | `frames`: pacing since the last `wm msg stats` and over `last_minute`; screens; workspaces with their apps; seats; wm's CPU and memory |
| `bar` | whether the bar runs, its CPU and memory, its state (the open card, workspace dots, popups) |
| `system` | CPU %, load, memory and swap, the hottest sensor, power profile, AC, battery percent, status and watts |
| `gpu` | the Intel GPU's clock (`now` 0 means asleep) and how busy it was |
| `top` | the 8 processes using the most CPU over the sample |
| `log` | the session's warnings and errors of the last 10 minutes (apps' own included) |

CPU figures are % of one core over the sample (`system.cpu_pct` is % of
the whole CPU). A section that can't be read says `error`, and the other
sections still come.

## Reading the frames

- `gaps."1"` are frames shown on the refresh right after the one before: on
  time. `gaps."2"` and `"3"` are missed frames; `"4+"` (up to 8 refreshes) is
  idle time between redraws, not a miss.
- `fps` averages over the whole span, idle included: it is not the
  animation's frame rate. Judge smoothness by the missed share,
  `(gaps.2 + gaps.3) / frames`; under 1% is smooth.
- `misses` lists each missed frame's timing: `late_ms` (its draw started
  late; wm was busy), `draw_ms` (drawing took that long) and `ready_ms` (when
  it was ready after the last refresh, against the refresh period, 16.7 ms at
  60 Hz). `draw_ms` and `commit_to_screen_ms` give the usual costs.
- Read `last_minute` for what just happened. To measure something you do,
  note `last_minute`, do it, and read `last_minute` again right after. For a
  repeatable check of the animations, run `test/fps-check.py` from the
  checkout. It moves workspaces, so ask the user first.

Frames are counted on real screens only (wm's DRM backend), not in a nested
or headless wm.
