#!/usr/bin/env python3
"""Live end-to-end test of rex-it2 in Rex. It needs no input.

Run it from any Rex pane on the machine where rex-it2 is installed:

    python3 rex-it2/e2e/live.py

It opens a background tab in your Rex session, loads the zsh function from
"rex-it2 init zsh", starts Claude through it with a fixed task, and lets
Claude start two named teammates. The checks read files and Rex state, never
Claude's screen: the team config, the Rex layout, the leader's transcript, the
REX_IT2_LOG event log, and the shim's private state directory. Exit status 0
means every check passed. On failure the tab stays open for inspection.
"""

import datetime
import json
import os
import secrets
import shlex
import shutil
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TEAMS = Path.home() / ".claude" / "teams"
PROJECTS = Path.home() / ".claude" / "projects"
EPS = 1e-6


class Fail(Exception):
    pass


class Run:
    def __init__(self):
        self.checks = []
        stamp = time.strftime("%Y%m%d-%H%M%S")
        self.dir = REPO / "rex-it2" / "target" / "live-e2e" / f"{stamp}-{secrets.token_hex(3)}"
        self.dir.mkdir(parents=True, mode=0o700)
        self.log_file = open(self.dir / "live.log", "a", encoding="utf-8")

    def log(self, message):
        line = f"{time.strftime('%H:%M:%S')} {message}"
        print(line, flush=True)
        self.log_file.write(line + "\n")
        self.log_file.flush()

    def check(self, name, ok, detail=""):
        self.checks.append((name, ok, detail))
        self.log(f"{'OK  ' if ok else 'FAIL'} {name}{': ' + detail if detail else ''}")
        if not ok:
            raise Fail(name)


def find_rex():
    candidates = []
    if os.environ.get("REX_BIN_DIR"):
        candidates.append(Path(os.environ["REX_BIN_DIR"]) / "rex")
    if shutil.which("rex"):
        candidates.append(Path(shutil.which("rex")))
    candidates.append(
        Path.home()
        / "Library/Application Support/com.superlogical.rex/RexServer/Versions/Current/Rex Server.app/Contents/MacOS/rex"
    )
    for path in candidates:
        if path.is_file() and os.access(path, os.X_OK):
            return str(path)
    raise Fail("rex CLI not found; set REX_BIN_DIR or add rex to PATH")


def sh(*args, env=None, check=True):
    result = subprocess.run(args, capture_output=True, text=True, env=env, stdin=subprocess.DEVNULL)
    if check and result.returncode != 0:
        raise Fail(f"{Path(args[0]).name} {args[1] if len(args) > 1 else ''} failed: {result.stderr.strip()}")
    return result


def wait_for(what, timeout, probe, interval=0.5):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = probe()
        if value:
            return value
        time.sleep(interval)
    raise Fail(f"timed out after {timeout}s waiting for {what}")


def iso_ms(value):
    if isinstance(value, (int, float)):
        return int(value if value > 1e11 else value * 1000)
    return int(datetime.datetime.fromisoformat(str(value).replace("Z", "+00:00")).timestamp() * 1000)


def leaf_rects(session, block):
    for window in session.get("windows", []):
        leaves = {}

        def walk(node):
            if isinstance(node, dict):
                if "block_id" in node and "rect" in node:
                    leaves[node["block_id"]] = node["rect"]
                for value in node.values():
                    walk(value)
            elif isinstance(node, list):
                for value in node:
                    walk(value)

        walk(window.get("layers", []))
        if block in leaves:
            return leaves
    return {}


def message_text(content):
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        return "\n".join(part.get("text", "") for part in content if isinstance(part, dict))
    return ""


def received_messages(team_name, names):
    """Teammate messages that reached the leader, from its session transcript.

    The inbox file is emptied as soon as the leader reads it, so it can miss a
    message. The transcript keeps every message with the time it arrived.
    """
    found = {}
    prefix = team_name.removeprefix("session-")
    for path in PROJECTS.glob(f"*/{prefix}*.jsonl"):
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            if entry.get("type") != "user":
                continue
            text = message_text(entry.get("message", {}).get("content"))
            for name in names:
                if f'teammate_id="{name}"' in text:
                    found.setdefault(name, []).append((iso_ms(entry["timestamp"]), text))
    return found


def teammate_prompt(name, token_path):
    path = shlex.quote(str(token_path))
    return (
        f"Run exactly this one Bash command: pwd && uuidgen > {path} && cat {path} . "
        "Then send one message to team-lead with SendMessage that contains the pwd output and the token "
        "that the command printed. Then stop and wait. Do nothing else."
    )


def leader_prompt(a, b, tokens):
    return (
        "This is an automated end-to-end test of teammate panes. Follow these steps exactly and do nothing else. "
        "Do not read or edit files and do not run commands yourself.\n"
        f'1. Spawn teammate "{a}" with the Agent tool: name "{a}", subagent_type "general-purpose", '
        f'description "e2e teammate", prompt: "{teammate_prompt(a, tokens[a])}"\n'
        f'2. Only after that Agent call has returned, spawn teammate "{b}" the same way: name "{b}", '
        f'subagent_type "general-purpose", description "e2e teammate", prompt: "{teammate_prompt(b, tokens[b])}"\n'
        "3. Then end your turn immediately. Do not sleep, poll or check on the teammates.\n"
        f"4. When messages from both {a} and {b} have arrived, shut both teammates down, then end your turn."
    )


def main():
    run = Run()
    rex = None
    window = None
    blocks = {}
    passed = False
    try:
        run.log(f"work dir: {run.dir}")
        leader_home = os.environ.get("REX_BLOCK", "")
        run.check("running inside Rex", leader_home.startswith("block:"), "REX_BLOCK is set")
        rex = find_rex()
        rex_it2 = shutil.which("rex-it2")
        run.check("rex-it2 on PATH", bool(rex_it2), rex_it2 or "not found")
        login = sh(os.environ.get("SHELL", "/bin/zsh"), "-lc", "command -v it2", check=False).stdout.strip()
        login_it2 = login.splitlines()[-1] if login else ""
        run.check(
            "login shell it2 is this package",
            bool(login_it2) and os.path.realpath(login_it2) == os.path.realpath(rex_it2),
            login_it2 or "it2 not found",
        )
        run.log(f"rex-it2 version: {sh(rex_it2, '--version').stdout.strip()}")
        claude = shutil.which("claude")
        if claude:
            run.log(f"claude version: {sh(claude, '--version', check=False).stdout.strip()}")

        suffix = secrets.token_hex(3)
        a, b = f"e2e-a-{suffix}", f"e2e-b-{suffix}"
        tokens = {name: run.dir / f"{name}.token" for name in (a, b)}
        it2_log = run.dir / "it2.log"
        os.close(os.open(it2_log, os.O_CREAT | os.O_WRONLY, 0o600))
        os.chmod(it2_log, 0o600)
        prompt = run.dir / "prompt.txt"
        prompt.write_text(leader_prompt(a, b, tokens), encoding="utf-8")
        whence = run.dir / "whence.txt"

        created = json.loads(
            sh(rex, "window", "new", "rex-it2-e2e", "-c", str(REPO), "--focus=false", "--json").stdout
        )
        window = created["window_id"]
        leader = created["block_ids"][0]
        blocks["leader"] = leader
        run.log(f"tab {window}, leader pane {leader}")

        def shell_ready(state={"last": None}):
            screen = sh(rex, "capture", "-b", leader, "--trim", check=False).stdout.strip()
            ready = bool(screen) and screen == state["last"]
            state["last"] = screen
            return ready

        wait_for("the new tab's shell prompt", 30, shell_ready)
        q = shlex.quote
        sh(rex, "send", "-b", leader, "--", f' eval "$(rex-it2 init zsh)"; whence -f claude > {q(str(whence))} 2>&1')
        sh(rex, "send-key", "-b", leader, "enter")
        text = wait_for("whence output", 15, lambda: whence.exists() and whence.read_text().strip())
        run.check("init defines claude via rex-it2", "rex-it2 claude" in text, " ".join(text.split()))

        sh(
            rex, "send", "-b", leader, "--",
            f' export REX_IT2_LOG={q(str(it2_log))}; claude --permission-mode default "$(<{q(str(prompt))})"',
        )
        sh(rex, "send-key", "-b", leader, "enter")
        started = time.time()
        run.log(f"claude started with teammates {a} and {b}")

        team_dir = None

        def find_team():
            nonlocal team_dir
            for config in TEAMS.glob("*/config.json"):
                try:
                    if config.stat().st_mtime < started - 5:
                        continue
                    members = {m.get("name"): m for m in json.loads(config.read_text()).get("members", [])}
                except (OSError, ValueError):
                    continue
                if a in members:
                    team_dir = config.parent
                    if b in members and all(
                        str(members[n].get("tmuxPaneId", "")).startswith("block:") for n in (a, b)
                    ):
                        return members
            return None

        members = wait_for("both teammates in the team config", 300, find_team)
        blocks[a] = members[a]["tmuxPaneId"]
        blocks[b] = members[b]["tmuxPaneId"]
        run.log(f"team {team_dir.name}: {a}={blocks[a]} {b}={blocks[b]}")
        run.check(
            "teammates use the iterm2 backend with Rex pane IDs",
            all(members[n].get("backendType") == "iterm2" for n in (a, b)),
            f"backendType={[members[n].get('backendType') for n in (a, b)]}",
        )

        it2_env = dict(os.environ, ITERM_SESSION_ID=f"rex:{leader}")

        def listed():
            out = sh(login_it2, "session", "list", env=it2_env, check=False)
            return set(out.stdout.split()) if out.returncode == 0 else None

        now = listed()
        run.check(
            "it2 session list shows both teammate panes",
            now is not None and {blocks[a], blocks[b], leader} <= now,
        )

        rects = leaf_rects(json.loads(sh(rex, "session", "inspect", "--json").stdout), leader)
        run.log(f"layout rects: { {k: rects.get(v) for k, v in blocks.items()} }")
        rl, ra, rb = rects.get(leader), rects.get(blocks[a]), rects.get(blocks[b])
        run.check("all three panes are in the test tab", None not in (rl, ra, rb))
        run.check(
            "first teammate is right of the leader",
            ra[0] >= rl[0] + rl[2] - EPS and abs(ra[1] - rl[1]) < EPS,
        )
        run.check(
            "second teammate is below the first",
            abs(rb[0] - ra[0]) < EPS and rb[1] >= ra[1] + ra[3] - EPS,
        )

        token_values = {}

        def delivered():
            for name, path in tokens.items():
                if name not in token_values and path.exists() and path.read_text().strip():
                    token_values[name] = path.read_text().strip()
            found = {}
            for name, messages in received_messages(team_dir.name, (a, b)).items():
                for at, text in messages:
                    if name in token_values and token_values[name].lower() in text.lower():
                        found.setdefault(name, at)
            return found if len(found) == 2 else None

        def first_close():
            for line in it2_log.read_text().splitlines():
                if line.endswith("role=it2 session close"):
                    return int(line.split()[0])
            return None

        received = wait_for("both teammates' tokens in the leader transcript", 300, delivered)
        run.check("leader received both teammates' tokens", True, f"message times {received}")
        close_ms = wait_for("the first it2 session close", 300, first_close, interval=0.1)
        run.check(
            "both messages arrived before the first pane close",
            max(received.values()) < close_ms,
            f"last message {max(received.values())}, first close {close_ms}",
        )

        gone = {}

        def all_gone():
            current = listed()
            if current is None:
                return None
            for name in (a, b):
                if name not in gone and blocks[name] not in current:
                    gone[name] = int(time.time() * 1000) - close_ms
            return len(gone) == 2

        wait_for("both teammate panes to close", 60, all_gone, interval=0.1)
        run.check("teammate panes closed", True, f"ms after first close: {gone}")

        def close_calls():
            events = it2_log.read_text().splitlines()
            closes = [e for e in events if e.endswith("session close")]
            # Each call logs its exit after the close, so wait for those lines too.
            exits = [e for e in events if e.split()[1:2] == ["role=it2"] and " exit=" in e]
            starts = [e for e in events if e.endswith("role=it2 start")]
            return (events, closes) if len(closes) >= 2 and len(exits) == len(starts) else None

        # A pane that closes by itself can disappear before Claude asks to close it.
        events, closes = wait_for("two it2 session close calls", 30, close_calls, interval=0.1)
        failures = [e for e in events if " exit=" in e and not e.endswith("exit=0")]
        run.log("it2 events:\n  " + "\n  ".join(events))
        run.check("two session close calls", len(closes) == 2, f"{len(closes)} calls")
        run.check("every it2 call exited 0", not failures, "; ".join(failures))

        tmp = sh("getconf", "DARWIN_USER_TEMP_DIR").stdout.strip()
        state = Path(tmp) / f"rex-it2-{os.getuid()}"
        leftovers = sorted(p.name for p in state.iterdir()) if state.is_dir() else []
        run.check("no private command state left", not leftovers, ", ".join(leftovers))
        passed = True
    except Fail as error:
        if not run.checks or run.checks[-1][1]:
            run.log(f"FAIL {error}")
            run.checks.append((str(error), False, ""))
    except KeyboardInterrupt:
        run.log("interrupted")
        run.checks.append(("interrupted", False, ""))
    finally:
        if window and rex:
            if passed:
                sh(rex, "window", "close", window, check=False)
                run.log("test tab closed")
            else:
                for name, block in blocks.items():
                    screen = sh(rex, "capture", "-b", block, "--trim", check=False).stdout
                    tail = "\n    ".join(screen.rstrip().splitlines()[-25:])
                    run.log(f"--- last lines of {name} ({block}):\n    {tail}")
                run.log(f"test tab kept open; close it with: rex window close {window}")
        print("\nSummary:")
        for name, ok, detail in run.checks:
            print(f"  {'OK  ' if ok else 'FAIL'} {name}")
        verdict = "PASS" if passed else "FAIL"
        run.log(f"{verdict}; log: {run.dir / 'live.log'}")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
