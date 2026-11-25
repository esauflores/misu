#!/usr/bin/env python3
"""Frame pacing on the real screen: runs Misu's animations in the live
session and reads wm's `wm msg stats` around each (DRM only, so not nested or
headless). A frame is on time when it shows on the refresh right after the
one before it; one 2 or 3 refreshes later is a missed frame (longer gaps are
idle time, not misses, as is the gap before an animation's first frame).

Scenarios, on two empty workspaces it picks (never the AI's or yours):
  slides     workspace slides between the two empty ones
  terminals  foot on one, slides over it
  columns    three foot columns, focus left and right (column scrolls)
  browser    foot and a Brave Origin column (a throwaway profile), slides
  vkcube     vkcube steady, then slides over it (an app drawing every frame)
  card       the bar's `calendar` card opening and closing
and with --workspace N, slides between your workspace N and an empty one
(nothing on it is touched).

Each scenario passes with at most 1% of its frames missed. Puts you back on
your workspace and closes what it opened. Takes about two minutes; keep
hands off the keyboard and pointer while it runs.

usage: test/fps-check.py [--workspace N] [scenario ...]"""

import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time

SCENARIOS = ("slides", "terminals", "columns", "browser", "vkcube", "card")
ROUNDS = 10        # animations per scenario, each way counted once
SETTLE = 0.6       # s between animations: the 250 ms slide plus idle
MAX_MISSED = 0.01  # share of frames that may miss


def msg(*args):
    out = subprocess.run(["wm", "msg", *map(str, args)], capture_output=True, text=True, timeout=10)
    reply = json.loads(out.stdout or "{}")
    if not reply.get("ok", True):
        sys.exit(f"wm msg {' '.join(map(str, args))}: {reply.get('error')}")
    return reply.get("result")


def tree():
    return msg("tree")


def window_ids():
    return {w["id"] for ws in tree()["workspaces"] for w in ws["windows"]}


def stats():
    s = msg("stats")
    g = s["gaps"]
    return {"frames": s["frames"], "on_time": g["1"], "missed": g["2"] + g["3"], "latency": s["commit_to_screen_ms"],
            "misses": s.get("misses", [])}


def usage(text):
    sys.exit(f"{text}\n\n{__doc__.split('usage: ')[1]}")


args = sys.argv[1:]
own = None
if "--workspace" in args:
    i = args.index("--workspace")
    if i + 1 >= len(args) or not args[i + 1].isdigit():
        usage("--workspace needs a number")
    own = int(args[i + 1])
    del args[i:i + 2]
if args and args[0] in ("-h", "--help"):
    print(__doc__)
    sys.exit(0)
picked = args or list(SCENARIOS)
for name in picked:
    if name not in SCENARIOS:
        usage(f"unknown scenario: {name}")
if not os.environ.get("WM_SOCK") or shutil.which("wm") is None:
    sys.exit("needs the Misu session: wm on PATH and WM_SOCK set")

t = tree()
if not t["screens"]:
    sys.exit("no screen: run it in the session on real hardware")
seat = t["seats"][0]
home = seat["workspace_number"]
ai = {s.get("ai_workspace") for s in t["screens"]}
# the workspace with this id has this number
numbers = {ws["id"]: ws["number"] for ws in t["workspaces"]}
# numbers 1-9 with no windows (wm makes a workspace when it's first shown)
busy = {ws["number"] for ws in t["workspaces"] if ws["windows"] or ws["id"] in ai} | {0, home}
free = [n for n in range(1, 10) if n not in busy]
if len(free) < 2:
    sys.exit("needs two empty workspaces")
A, B = free[-2], free[-1]
if own is not None and own not in numbers.values():
    sys.exit(f"no workspace {own}")

procs = []
profile = tempfile.mkdtemp(prefix="fps-check-brave-")


def spawn(*cmd):
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    procs.append(p)
    return p


def wait_window(before, timeout=15):
    """The new window's id, once one has mapped."""
    end = time.time() + timeout
    while time.time() < end:
        new = window_ids() - before
        if new:
            return new.pop()
        time.sleep(0.2)
    return None


def close_all():
    for p in procs:
        try:
            os.killpg(p.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
    # Brave's own processes leave the group: find them by the profile
    subprocess.run(["pkill", "-f", f"user-data-dir={profile}"], capture_output=True)
    for p in procs:
        try:
            p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
    procs.clear()
    time.sleep(0.5)


def slides(a, b):
    msg("workspace", a)
    time.sleep(SETTLE)
    msg("stats")
    for _ in range(ROUNDS // 2):
        msg("workspace", b)
        time.sleep(SETTLE)
        msg("workspace", a)
        time.sleep(SETTLE)
    return stats()


def terminal():
    before = window_ids()
    spawn("foot", "-o", "colors.background=203040", "sh", "-c", "ls -la /usr/bin | head -300; exec sleep 600")
    if wait_window(before) is None:
        sys.exit("foot never showed a window")


def run(name):
    if name == "slides":
        return slides(A, B)
    if name == "terminals":
        msg("workspace", A)
        terminal()
        time.sleep(1)
        return slides(A, B)
    if name == "columns":
        msg("workspace", A)
        for _ in range(3):
            terminal()
        time.sleep(1)
        msg("stats")
        for _ in range(ROUNDS // 2):
            msg("focus", "left")
            time.sleep(SETTLE)
            msg("focus", "right")
            time.sleep(SETTLE)
        return stats()
    if name == "browser":
        if shutil.which("brave-origin") is None:
            return None
        msg("workspace", A)
        terminal()
        before = window_ids()
        spawn("brave-origin", f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check",
              "https://en.wikipedia.org/wiki/Frame_rate")
        if wait_window(before, 30) is None:
            sys.exit("Brave never showed a window")
        time.sleep(4)  # the page loads
        msg("focus", "left")  # the terminal in view, Brave a column beside, as you'd keep them
        time.sleep(1)
        return slides(A, B)
    if name == "vkcube":
        if shutil.which("vkcube") is None:
            return None
        msg("workspace", A)
        before = window_ids()
        spawn("vkcube")
        if wait_window(before) is None:
            sys.exit("vkcube never showed a window")
        time.sleep(2)
        msg("stats")
        time.sleep(5)
        steady = stats()
        report("vkcube steady", steady)
        return slides(A, B)
    if name == "card":
        if subprocess.run(["pgrep", "-f", "qs -c misu"], capture_output=True).returncode:
            return None
        qs = lambda *a: subprocess.run(["qs", "-c", "misu", "ipc", "call", *a], capture_output=True, text=True)
        msg("workspace", B)
        time.sleep(SETTLE)
        qs("menu", "toggle", "calendar")
        time.sleep(0.5)
        card = json.loads(qs("inspect", "state").stdout or "{}").get("card")
        qs("menu", "toggle", "calendar")
        if not card:
            print("card: the bar opened no card; it may be on a placeholder screen (restart it: "
                  "qs kill -c misu; setsid -f qs -c misu)")
            return {"frames": 0, "on_time": 0, "missed": 0, "latency": {}, "fail": True}
        time.sleep(SETTLE)
        msg("stats")
        for _ in range(ROUNDS):
            qs("menu", "toggle", "calendar")
            time.sleep(0.5)
        return stats()


failed = []


def report(name, s):
    frames = s["on_time"] + s["missed"]
    share = s["missed"] / frames if frames else 0
    bad = s.get("fail") or frames == 0 or share > MAX_MISSED
    lat = s["latency"]
    print(f"{name:<16} {s['on_time']:>5} on time {s['missed']:>3} missed ({share:5.1%})  "
          f"commit to screen {lat.get('avg', 0):4.1f} ms avg, {lat.get('max', 0):4.1f} max  "
          f"{'FAIL' if bad else 'ok'}")
    # each missed frame's timing (a wm that reports it): how late its draw
    # started, how long it took, and when it was ready after the last flip
    for m in s.get("misses", []):
        fmt = lambda v: "-" if v is None else f"{v:.1f}"
        print(f"{'':<16}   missed: started {fmt(m['late_ms'])} ms late, drew in {fmt(m['draw_ms'])} ms, "
              f"ready {fmt(m['ready_ms'])} ms after the flip")
    if bad:
        failed.append(name)


print(f"on workspaces {A} and {B}; back to {home} after")
try:
    for name in picked:
        s = run(name)
        if s is None:
            print(f"{name:<16} skipped (not installed or not running)")
        else:
            report(name, s)
        close_all()
    if own is not None:
        report(f"workspace {own}", slides(own, B))
finally:
    close_all()
    shutil.rmtree(profile, ignore_errors=True)
    msg("workspace", home)

print("FAIL: " + ", ".join(failed) if failed else "all within 1% missed")
sys.exit(1 if failed else 0)
