"""One run: one agent, one tool, one task, and the row that tells of it. The
agent is Claude Code with no tool of its own and no settings of the person."""

import contextlib
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import threading
import time
import tomllib
from datetime import datetime
from pathlib import Path

import stockroom
import tasks

HERE = Path(__file__).resolve().parent
SAY = ("Use only the tools of the server `tool`. When you are done, end your reply with one line that holds the answer "
       "alone, as short as it can be, or the word done when nothing was asked.\n\nTask: ")
# All of this computer's variables that reach the agents and the tools, so that no
# token, key or setting beside them does. The last line is how Claude Code signs in.
PASSED_ON = set("""
    ALLUSERSPROFILE APPDATA COMMONPROGRAMFILES COMMONPROGRAMFILES(X86) COMMONPROGRAMW6432 COMSPEC HOMEDRIVE HOMEPATH
    HTTP_PROXY HTTPS_PROXY LOCALAPPDATA NODE_EXTRA_CA_CERTS NO_PROXY NUMBER_OF_PROCESSORS OS PATH PATHEXT
    PROCESSOR_ARCHITECTURE PROGRAMDATA PROGRAMFILES PROGRAMFILES(X86) PROGRAMW6432 PUBLIC SYSTEMDRIVE SYSTEMROOT
    USERDOMAIN USERNAME USERPROFILE WINDIR
    ANTHROPIC_API_KEY ANTHROPIC_AUTH_TOKEN ANTHROPIC_BASE_URL CLAUDE_CODE_OAUTH_TOKEN CLAUDE_CONFIG_DIR""".split())
# What the model's service answers when the request itself is at fault: what is in it is the tool's.
REFUSED = (400, 413, 422)
STOP = threading.Event()  # set on Ctrl+C, and ends every run that is going on


def behind(path):
    """The command that starts `path` without cmd.exe, which cuts arguments at the end of a line. npm puts a script
    before a program: `"%dp0%\\node_modules\\x\\x.exe" %*`, or a .js file for Node. None when it is another script."""
    path = Path(path)
    if path.suffix.lower() not in (".cmd", ".bat"):
        return [str(path)]
    said = path.read_text(encoding="utf-8", errors="replace")
    found = re.findall(r'"%(?:~dp0|dp0%)[\\/]*([^"%]+\.(?:exe|[cm]?js))"\s*%\*', said, re.I)
    program = path.parent / found[-1].replace("\\", "/") if found else None
    if not program or not program.is_file():
        return None
    if program.suffix.lower() == ".exe":
        return [str(program)]
    node = path.parent / "node.exe"
    node = str(node) if node.is_file() else shutil.which("node")
    return [node, str(program)] if node else None


def harness():
    """The command that starts Claude Code."""
    path = shutil.which("claude")
    command = behind(path) if path else None
    if not command:
        raise SystemExit("Claude Code is not on this computer's PATH." if not path else
                         f"The program behind {path} was not found. Put the folder of claude.exe on your PATH.")
    return command


def tools(programs):
    """The tools of tools.toml that are on this computer. `programs` maps a name to a program file."""
    found = {}
    for name, tool in tomllib.loads((HERE / "tools.toml").read_text(encoding="utf-8")).items():
        program = programs.get(name) or shutil.which(tool["command"][0])
        start = behind(program) if program and Path(program).is_file() else None
        if not start:
            print(f"{name}: no program `{tool['command'][0]}` was found on this computer, so it is skipped")
            continue
        said = subprocess.run([*start, "--version"], capture_output=True, encoding="utf-8", errors="replace").stdout
        version = re.search(r"\d+\.\d+\S*", said)
        # Two builds of one version differ in the hash of the program file.
        digest = hashlib.sha256(Path(start[-1]).read_bytes()).hexdigest()[:8]
        found[name] = {**tool, "name": name, "command": [*start, *tool["command"][1:]],
                       "version": f"{version.group() if version else 'unknown'} ({digest})"}
    return found


def clear(folder, patience=20):
    """Removes a run's folder. Windows lets go of a file a moment after the process that held it."""
    until = time.monotonic() + patience
    while True:
        shutil.rmtree(folder, ignore_errors=True)
        if not Path(folder).exists():
            return
        if time.monotonic() > until:
            print(f"WARNING: {folder} could not be removed. Delete it yourself: it may hold a browser's profile.")
            return
        time.sleep(0.25)


@contextlib.contextmanager
def run_folder():
    """A new folder that holds all a run leaves: what the tool stores, and its temporary files."""
    folder = Path(tempfile.mkdtemp(prefix="benchmark-")).resolve()
    try:
        (folder / "temp").mkdir()
        yield folder
    finally:
        clear(folder)


def environment(folder):
    kept = {name: value for name, value in os.environ.items() if name.upper() in PASSED_ON}
    return {**kept, "TEMP": str(folder / "temp"), "TMP": str(folder / "temp")}


def server(tool, folder):
    """How the tool's server is started for the run in `folder`, once the files it reads are written there."""
    def filled(text):  # with slashes: a backslash would have to be doubled inside a file
        return text.replace("{run}", folder.as_posix())
    for name, text in tool.get("files", {}).items():
        (folder / name).write_text(filled(text), encoding="utf-8")
    return {"type": "stdio", "command": tool["command"][0], "args": [filled(a) for a in tool["command"][1:]],
            "env": {name: filled(value) for name, value in tool.get("env", {}).items()}}


def command(tool, model, folder):
    """Claude Code with that tool alone. What is asked goes to its standard input."""
    config = folder / "mcp.json"
    config.write_text(json.dumps({"mcpServers": {"tool": server(tool, folder)}}), encoding="utf-8")
    denied = [f"mcp__tool__{name}" for name in tool.get("denied", [])]
    return [*harness(), "-p", "--model", model, "--tools", "", "--setting-sources", "",
            "--strict-mcp-config", "--mcp-config", str(config), "--allowedTools", "mcp__tool",
            *(["--disallowedTools", *denied] if denied else []),
            "--no-session-persistence", "--output-format", "stream-json", "--verbose"]


def events(lines):
    for line in lines:
        with contextlib.suppress(ValueError):  # a line that is not whole yet, or no message at all
            event = json.loads(line)
            if isinstance(event, dict):
                yield event


def offered(tool):
    """The names of the tools a server has, asked as an MCP client asks. None of them when it does not answer."""
    import hidden
    names = set()
    with run_folder() as folder, hidden.Desktop(bool(tool.get("needs_real_screen"))) as desktop:
        start, said = server(tool, folder), folder / "said.jsonl"
        read, write = os.pipe()
        with open(read, "rb") as theirs, open(write, "wb", buffering=0) as ours:
            desktop.start([start["command"], *start["args"]], str(said), folder,
                          {**environment(folder), **start["env"]}, theirs)

            def ask(method, number=None, **params):
                message = {"jsonrpc": "2.0", "method": method, "params": params, **({"id": number} if number else {})}
                ours.write(json.dumps(message).encode() + b"\n")
                until = time.monotonic() + 30
                while number and time.monotonic() < until:
                    for event in events(said.read_text(encoding="utf-8", errors="replace").splitlines()):
                        if event.get("id") == number:
                            return event.get("result") or {}
                    time.sleep(0.1)
                return {}
            with contextlib.suppress(OSError):  # a server that ended takes no more questions
                ask("initialize", 1, protocolVersion="2025-06-18", capabilities={},
                    clientInfo={"name": "benchmark", "version": "1"})
                ask("notifications/initialized")
                number, more = 2, {}
                while more is not None:
                    page = ask("tools/list", number, **more)
                    names |= {one["name"] for one in page.get("tools", [])}
                    number, more = number + 1, {"cursor": page["nextCursor"]} if page.get("nextCursor") else None
    return names


def check_denied(tool):
    """Stops when a denied name is none of the server's: the tool that was meant would reach the model."""
    denied = set(tool.get("denied", []))
    unknown = denied - offered(tool) if denied else set()
    if unknown:
        raise SystemExit(f"{tool['name']}: its server lists no tool called {', '.join(sorted(unknown))}, which "
                         "tools.toml denies. Nothing was run. Correct the names there, or leave the tool out (--tools).")


def finished(desktop, command, out, limit, more=lambda: 0, **how):
    """Runs a command: its exit code and the seconds it took. The code is None when `limit` seconds and those of
    `more()` ran out. `desktop.ended` waits a moment only, since Python sees Ctrl+C between two waits."""
    process, started = desktop.start(command, out, **how), time.monotonic()
    while (code := desktop.ended(process)) is None:
        passed = time.monotonic() - started
        if STOP.is_set():
            raise KeyboardInterrupt
        if passed > limit and passed > limit + more():
            break
    return code, time.monotonic() - started


def moment(event):
    return datetime.fromisoformat(event["timestamp"]).timestamp() if event.get("timestamp") else None


def covered(spans):
    """The seconds inside at least one of `spans`: two waits at the same time pass once."""
    total, end = 0.0, float("-inf")
    for since, until in sorted(spans):
        total += max(0.0, until - max(since, end))
        end = max(end, until)
    return total


def measured(lines, hidden_waits=(), now=None):
    """What a stream says of its run: the numbers of a row and the answer, with three texts that are mostly empty.
    `blame` is what went wrong by the tool's own doing. `void` is a failure of the harness or the model's service.
    `outage` is one that was still going on when the stream ends, which counts when the time ran out. `now` ends
    the waits that are still open."""
    calls, waits, spans, failed, first, final, fault = [], {}, [], 0, {}, {}, None
    outage = "the model's service never answered"
    for event in events(lines):
        kind = event.get("type"), event.get("subtype")
        if kind == ("system", "init"):
            first = event
        elif kind == ("system", "api_retry"):
            outage = f"the model's service gave no answer until the end ({event.get('error_status') or 'no connection'})"
        elif kind[0] == "result":
            final = event
        elif kind[0] == "assistant":
            outage, fault = "", event.get("error")
        content = (event.get("message") or {}).get("content")
        for part in content if isinstance(content, list) else []:
            if part.get("type") == "tool_use":
                name = part["name"].removeprefix("mcp__tool__")
                calls.append(name)
                if name in hidden_waits and moment(event):
                    waits[part.get("id")] = moment(event)
            if part.get("type") == "tool_result":
                failed += bool(part.get("is_error"))
                since = waits.pop(part.get("tool_use_id"), None)
                if since and moment(event):
                    spans.append((since, moment(event)))
    spans += [(since, now) for since in waits.values() if now]
    usage = final.get("usage") or {}

    def tokens(*names):
        return sum(usage.get(name) or 0 for name in names) if usage else None
    void = blame = ""
    states = [one.get("status") for one in first.get("mcp_servers") or []]
    status = final.get("api_error_status")
    if first and states != ["connected"] and not calls:
        blame = f"its server did not start ({', '.join(map(str, states)) or 'not there'})"
    if status in REFUSED and fault != "billing_error":
        blame = f"the model's service refused what it sent ({status})"
    elif status or final.get("terminal_reason") == "api_error":
        void = f"the model's service failed ({status or fault or 'no reason given'})"
    return {
        # The exact ids: the one asked for, and any other the harness used beside it.
        "model": ", ".join(final.get("modelUsage") or [first.get("model") or "unknown"]),
        "harness": f"Claude Code {first.get('claude_code_version', 'unknown')}",
        "calls": len(calls), "failed_calls": failed,
        "tokens_read": tokens("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"),
        "tokens_new": tokens("input_tokens", "cache_creation_input_tokens"),
        "tokens_written": tokens("output_tokens"),
        # None for a run that was stopped: its stream counts too few of the tokens
        # written, so the cost cannot be worked out.
        "cost_usd": final.get("total_cost_usd"),
        "model_seconds": round((final.get("duration_api_ms") or 0) / 1000, 1) if final else None,
        "hidden_wait_seconds": round(covered(spans), 1),
        "tools_called": calls, "answer": str(final.get("result") or ""), "void": void, "blame": blame, "outage": outage,
    }


def judged(name, row, code, held, timeout):
    """`row` with `right`, `why` and `void`, by the rule of the task and by how the run ended."""
    row = dict(row)
    answer, blame, outage = row.pop("answer"), row.pop("blame"), row.pop("outage")
    right, why = tasks.grade(name, answer, held)
    # Windows and the web leave nothing to look at, and a model may know such an answer.
    if tasks.TASKS[name].group != "stockroom" and row["calls"] == row["failed_calls"]:
        blame = blame or "no call of its tools succeeded"
    if code is None:
        blame, row["void"] = f"it ran out of its {timeout} s", outage
    elif not row["void"] and row["cost_usd"] is None:
        row["void"] = f"the harness ended with {code} and no result"
    return {**row, "right": right and not blame and not row["void"], "why": "; ".join(filter(None, (blame, why))),
            "answer": tasks.last_line(answer)[:200]}


def one(tool, name, stream, model="haiku", timeout=180, app="Stockroom", shown=False):
    """Runs one agent on one task and gives its row. `stream` is the file for the raw messages."""
    import hidden
    waits = () if shown else tool.get("hidden_waits", ())

    def read():
        return measured(stream.read_text(encoding="utf-8", errors="replace").splitlines(), waits, time.time())

    def more():  # as long again at most, or a tool that only ever waits would never end
        return min(timeout, read()["hidden_wait_seconds"])
    stockroom.forget(app)
    with run_folder() as folder:
        ask = folder / "ask.txt"
        ask.write_text(SAY + tasks.TASKS[name].ask.format(app=app), encoding="utf-8", newline="\n")
        with open(ask, "rb") as said, hidden.Desktop(shown) as desktop:
            code, seconds = finished(desktop, command(tool, model, folder), str(stream), timeout, more,
                                     cwd=folder, env=environment(folder), said=said)
            row = read()
        held = stockroom.held(app)
    row = judged(name, row, code, held, timeout)
    return {"tool": tool["name"], "tool_version": tool["version"], "task": name, "right": row.pop("right"),
            "why": row.pop("why"), "seconds": round(seconds - row["hidden_wait_seconds"], 1), **row,
            "date": time.strftime("%Y-%m-%d"), "real_screen": shown}
