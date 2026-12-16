#!/usr/bin/env python3
"""The bar, checked headless: a copy of modules/bar runs under wm nested in a
headless cage, on a D-Bus session of its own (so the notifications are its,
not the desktop bar's), driven by IPC and read back with `ipc call inspect
state`. Nothing shows on screen and the running bar is left alone.

Checks that the bar loads with a clean log; the workspace dots (1-5, and up
to a busy 7 with no gaps); every card builds and fits the screen's share
(Config.cardMaxHeight) without scrolling its frame (a list scrolls inside);
notification popups expire on their own. Leaves a screenshot of
each card in the out dir (default: a new temp dir; printed at the end).

With --review, the `misu/work` tier, through pi (`pi --mode json`), looks at
each screenshot for
what the numbers can't show: text cut off or overlapping, a glyph shown as its
name, rows out of line. Its flags fail the run too, with its reason; the cost
is printed (about $0.01). Optional, off by default.

Needs cage, wlr-randr, foot, quickshell, grim, notify-send, dbus-daemon and
node, wm (the release build in wm/target if there is one, else wm on PATH),
and pi, on the `misu/work` tier, for --review.
usage: test/bar-check.py [--review] [out dir] [bar dir, default modules/bar]"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REVIEW_MODEL = "misu/work"  # the cheapest tier (DeepSeek, direct at the provider), as the browser eval
TIMEOUT = 15
# Logged by Qt or Quickshell with no desktop session around it, not the bar.
HARMLESS = ("qt.qpa.services", "Failed to register with host portal")

review = "--review" in sys.argv
args = [a for a in sys.argv[1:] if a != "--review"]
for tool in ("cage", "wlr-randr", "foot", "quickshell", "grim", "notify-send", "dbus-daemon", "node") + ("pi",) * review:
    if not shutil.which(tool):
        sys.exit(f"bar-check: needs {tool}")
release = ROOT / "wm/target/release/wm"
wm_bin = str(release) if release.exists() else shutil.which("wm") or sys.exit("bar-check: needs wm")

out = Path(args[0] if args else tempfile.mkdtemp(prefix="bar-check-")).resolve()
out.mkdir(parents=True, exist_ok=True)
tmp = Path(tempfile.mkdtemp(prefix="bar-check-run-"))
runtime = tmp / "run"
runtime.mkdir(mode=0o700)
procs = []
failures = []


def wait_for(what, f, timeout=TIMEOUT):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        value = f()
        if value:
            return value
        time.sleep(0.1)
    raise TimeoutError(f"timed out waiting for {what}")


def spawn(args, log, **env):
    with open(tmp / log, "w") as logfile:  # the child keeps its own copy
        p = subprocess.Popen(args, env={**os.environ, "XDG_RUNTIME_DIR": str(runtime), **env},
                             stdout=logfile, stderr=logfile, start_new_session=True)
    procs.append(p)
    return p


def check(name, ok, detail=""):
    print(("ok    " if ok else "FAIL  ") + name + (f": {detail}" if detail != "" and not ok else ""))
    if not ok:
        failures.append(name)


def expect(name, get, want):
    """check that get() comes to be `want` in time."""
    try:
        wait_for(name, lambda: get() == want)
        check(name, True)
    except TimeoutError:
        check(name, False, get())


def bad_log_lines():
    lines = (tmp / "bar.log").read_text(errors="replace").splitlines()
    return [line for line in lines if ("WARN" in line or "ERROR" in line) and not any(h in line for h in HARMLESS)]


try:
    # A D-Bus session of its own, so the notifications are this bar's. What it
    # starts (the accessibility bus the bar's Qt asks for) lives in the check's
    # runtime folder: in the desktop's, it took over and, on exit, deleted the
    # desktop's own accessibility bus socket.
    read, write = os.pipe()
    with open(tmp / "dbus.log", "w") as log:
        procs.append(subprocess.Popen(["dbus-daemon", "--session", "--nofork", f"--print-address={write}"],
                                      pass_fds=(write,), stdout=subprocess.DEVNULL, stderr=log,
                                      env={**os.environ, "XDG_RUNTIME_DIR": str(runtime)},
                                      start_new_session=True))
    os.close(write)
    os.environ["DBUS_SESSION_BUS_ADDRESS"] = os.fdopen(read).readline().strip()

    # A headless cage, and wm in it as a window; wlr-randr makes cage's
    # 1280x720 output the laptop's 1366x768.
    shown = tmp / "display"
    env_clear = {"WAYLAND_DISPLAY": "", "WM_SOCK": "", "DISPLAY": ""}
    spawn(["cage", "--", "sh", "-c", "wlr-randr --output HEADLESS-1 --custom-mode 1366x768 && "
           f"echo \"$WAYLAND_DISPLAY\" > '{shown}'; exec sleep infinity"],
          "cage.log", WLR_BACKENDS="headless", WLR_LIBINPUT_NO_DEVICES="1", **env_clear)
    host = wait_for("headless cage at 1366x768", lambda: shown.exists() and shown.read_text().strip())
    (tmp / "wm.json").write_text("{}")
    spawn([wm_bin, "--backend", "winit", "--config", str(tmp / "wm.json")], "wm.log",
          WAYLAND_DISPLAY=host, WM_SOCK="")
    sock = wait_for("wm's socket", lambda: next(runtime.glob("wm.*.sock"), None))
    display = sock.name.removeprefix("wm.").removesuffix(".sock")
    client = {"XDG_RUNTIME_DIR": str(runtime), "WAYLAND_DISPLAY": display, "WM_SOCK": str(sock)}

    def wm(*args):
        r = subprocess.run([wm_bin, "msg", *args], env={**os.environ, **client}, capture_output=True, text=True,
                           check=False)  # a refusal is a reply too
        return json.loads(r.stdout or "null")

    # The bar from a copy, so Quickshell's .qmlls.ini in the checkout stays
    # as it is; its own config, state and cache dirs (default settings).
    bar = tmp / "bar"
    source = Path(args[1]) if len(args) > 1 else ROOT / "modules/bar"
    shutil.copytree(source, bar, ignore=shutil.ignore_patterns(".qmlls*"))
    for d in ("config", "state", "cache"):
        (tmp / d).mkdir()
    palette = Path(os.environ.get("XDG_STATE_HOME", Path.home() / ".local/state")) / "rice"
    if palette.is_dir():
        shutil.copytree(palette, tmp / "state/rice", ignore=shutil.ignore_patterns("*mode"))
    # Use fixed usage data. The real CLI can contact providers and send quota
    # alerts to this session, interfering with the notification check.
    bin_dir = tmp / "bin"
    bin_dir.mkdir()
    usage_cli = bin_dir / "ai-usagebar"
    usage_report = {
        "schema_version": 1,
        "entries": [
            {
                "id": "anthropic", "display_name": "Claude", "status": "ok",
                "sections": [{"type": "metric", "label": "Session (5h)", "percent": 24, "value": "24%"}],
            },
            {
                "id": "openai", "display_name": "Codex", "status": "ok",
                "sections": [{"type": "metric", "label": "Session (5h)", "percent": 36, "value": "36%"}],
            },
        ],
    }
    usage_cli.write_text(f"#!/bin/sh\nprintf '%s\\n' '{json.dumps(usage_report)}'\n")
    usage_cli.chmod(0o755)
    bar_env = {**client, "XDG_CONFIG_HOME": str(tmp / "config"), "XDG_STATE_HOME": str(tmp / "state"),
               "XDG_CACHE_HOME": str(tmp / "cache"), "PATH": f"{bin_dir}:{Path(wm_bin).parent}:{os.environ['PATH']}",
               # the desktop's PipeWire, read only (the audio card lists its devices)
               "PIPEWIRE_RUNTIME_DIR": os.environ.get("XDG_RUNTIME_DIR", f"/run/user/{os.getuid()}")}
    spawn(["quickshell", "-p", str(bar)], "bar.log", **bar_env)

    def ipc(*args):
        r = subprocess.run(["quickshell", "-p", str(bar), "ipc", "call", *args],
                           env={**os.environ, **bar_env}, capture_output=True, text=True,
                           check=False)  # fails until the bar is up
        return r.stdout.strip()

    def state():
        try:
            return json.loads(ipc("inspect", "state"))
        except json.JSONDecodeError:
            return None

    def shot(name):
        subprocess.run(["grim", str(out / f"{name}.png")], check=True,
                       env={**os.environ, "XDG_RUNTIME_DIR": str(runtime), "WAYLAND_DISPLAY": host})

    wait_for("the bar to load", lambda: "misu: loaded" in (tmp / "bar.log").read_text(errors="replace"))
    wait_for("the bar's IPC", state)
    check("loads with a clean log", not bad_log_lines(), "; ".join(bad_log_lines()))

    # Workspace dots.
    def dots():
        return state()["dots"]
    expect("five dots to start", dots, [str(n) for n in range(1, 6)])
    wm("seat", "0", "workspace", "7")
    wm("seat", "0", "spawn", "foot")
    wait_for("foot on 7", lambda: any(w.get("app_id") == "foot" for ws in wm("tree")["result"]["workspaces"]
                                      if ws["number"] == 7 for w in ws["windows"]))
    expect("a busy 7 shows dots 1-7", dots, [str(n) for n in range(1, 8)])
    shot("rail")

    # Every card: built, within the screen's share, closed again.
    cards = json.loads(subprocess.run(
        ["node", "-e", ("const p = new Function(require('fs').readFileSync(process.argv[1], 'utf8')"
                        " + ';return plugins')(); console.log(JSON.stringify(Object.keys(p).filter(k => p[k].popout)))"),
         str(bar / "plugins/index.js")], capture_output=True, text=True, check=True).stdout)
    for kind in cards:
        ipc("menu", "toggle", kind)
        try:
            card = wait_for(f"the {kind} card", lambda k=kind: (s := state()) and s["card"]
                            and s["card"]["kind"] == k and s["card"]["built"] and s["card"])
            time.sleep(0.4)  # the reveal
            card = state()["card"]
            shot(f"card-{kind}")
            # The frame clamps a card to max and scrolls the rest, so a card
            # fits when its frame doesn't scroll; lists scroll inside it.
            check(f"{kind} card fits without scrolling its frame",
                  not card["scrolls"] and card["content"] <= card["max"], card)
        except TimeoutError:
            check(f"{kind} card builds", False, state())
        ipc("menu", "toggle", kind)
        wait_for(f"the {kind} card to close", lambda: state()["card"] is None)
    check("cards leave the log clean", not bad_log_lines(), "; ".join(bad_log_lines()))

    # Notifications expire on their own deadline.
    deadlines = {}
    for summary, ms in (("first", 1500), ("second", 2500)):
        subprocess.run(["notify-send", "-t", str(ms), summary, "bar-check"], check=True)
        deadlines[summary] = time.monotonic() + ms / 1000

    def popups():
        return state()["popups"]
    try:
        wait_for("both popups", lambda: sorted(popups()) == ["first", "second"])
        check("popups show", True)
        time.sleep(0.4)
        shot("popups")
        # Allow for the bar's 250 ms expiry timer and IPC polling latency.
        wait_for("the first to expire", lambda: popups() == ["second"],
                 deadlines["first"] + 0.8 - time.monotonic())
        wait_for("the second to expire", lambda: popups() == [],
                 deadlines["second"] + 0.8 - time.monotonic())
        check("popups expire, each on its own deadline", True)
    except TimeoutError:
        check("popups show and expire", False, popups())
finally:
    for p in procs:
        try:
            os.killpg(p.pid, 15)
        except ProcessLookupError:
            pass
    for p in procs:
        p.wait()
    if failures or sys.exc_info()[0]:
        for log in tmp.glob("*.log"):
            shutil.copy(log, out / log.name)
    shutil.rmtree(tmp, ignore_errors=True)

PROMPT = """You review one screenshot of Misu's bar, taken by an automated test.
It is a 1366x768 screen: a terminal window, the bar's rail (a dark strip down
the right edge with icons and workspace dots), and in card-<name>.png the card
that rail button opens, beside the rail; popups.png has two notifications at
the top. The test machine has no media playing, may have no battery, devices or
history, and its clock and data are arbitrary: empty lists and placeholder
states are expected, not defects.

The image is {files}.

Flag only clear visual defects: text cut off or clipped by an edge, text or
icons overlapping, content spilling outside its card, rows or columns out of
line, an icon shown as a word (a Material Symbols name like "volume_up" in
place of its glyph) or as an empty box, a card that is blank where it should
have a title and content, text unreadable against its background.

Answer with only a JSON object, no other text: {{"ok": true or false, "issue": "<the defect in a few words, or \\"\\">"}}."""


def review_shots():
    files = sorted(p.name for p in out.glob("*.png"))
    # The work tier looks at the screenshots one by one through pi, each
    # attached by its path (@FILE); the answer is JSON, so no schema flag is
    # needed.
    verdicts, cost = {}, 0.0
    for name in files:
        image = out / name
        r = subprocess.run(
            ["pi", "--mode", "json", "--no-session", "-nc", "-ns", "-np", "-na",
             "--model", REVIEW_MODEL, "--thinking", "off", "-nt",
             f"@{image}", PROMPT.format(files=str(image))],
            cwd=out, capture_output=True, text=True, check=False, timeout=600)
        answer = r.stdout
        # json: the last assistant message carries the answer, its usage the cost.
        try:
            events = [json.loads(l) for l in r.stdout.splitlines() if l.strip()]
            finals = [e["message"] for e in events if e.get("type") == "message_end"
                      and e.get("message", {}).get("role") == "assistant"
                      and e["message"].get("stopReason") != "toolUse"]
            if finals:
                answer = "".join(b.get("text") or "" for b in finals[-1].get("content", []) if b.get("type") == "text")
                cost += finals[-1].get("usage", {}).get("cost", {}).get("total") or 0
        except (json.JSONDecodeError, AttributeError, KeyError):
            pass
        # The answer is JSON as asked; find its object first to last brace.
        try:
            verdict = json.loads(answer[answer.index("{"):answer.rindex("}") + 1])
            verdicts[name] = {"ok": bool(verdict.get("ok")), "issue": verdict.get("issue") or ""}
        except (ValueError, json.JSONDecodeError, KeyError):
            check(f"pi reviews the screenshots: {name}", False, (answer or r.stderr)[-300:])
            return
    for name in files:
        v = verdicts.get(name)
        check(f"looks right (pi): {name}", bool(v and v["ok"]), v["issue"] if v else "not reviewed")
    print(f"      review: {REVIEW_MODEL} (pi), ${cost:.3f}")


if review and not any(n.startswith(("loads", "the bar")) for n in failures):
    review_shots()
print(f"\n{len(failures)} failed; screenshots in {out}")
sys.exit(1 if failures else 0)
