"""Compares tools that work desktop apps for an AI model, on this computer.

    python run.py tasks            one agent per task, each tool in turn
    python run.py together         the same jobs one after another and all at once
    python run.py steps            offhand's own steps, with no model

Every run is a line of a file in results/, which tables.py turns into the tables
of README.md. The raw messages stay in streams/, which Git ignores. Windows only;
Python 3.11 or later and nothing to install."""

import argparse
import json
import sys
import threading
import time
from concurrent import futures
from pathlib import Path

import agent
import pages
import rows
import stockroom
import tasks

HERE = Path(__file__).resolve().parent
WAYS = ("one after another", "all at once")
TABS = ("Order", "Items", "Shelves", "Staff", "Floor")


def options():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("kind", choices=("tasks", "together", "steps"))
    parser.add_argument("--tools", help="names from tools.toml, with commas between; all of them unless given")
    parser.add_argument("--tasks", help="tasks (s1,p3) or groups (stockroom, windows, pages, web); "
                                        "all but web unless given, and s1,s2,s3,s4 for `together`")
    parser.add_argument("--rounds", type=int, default=6,
                        help="how often each is run (6: two or three tools then go first equally often)")
    parser.add_argument("--model", default="haiku", help="the model as Claude Code takes it (haiku, its smallest)")
    parser.add_argument("--timeout", type=int, default=180, help="seconds one agent is given (180)")
    parser.add_argument("--exe", action="append", default=[], metavar="NAME=FILE", help="the program file of a tool")
    parser.add_argument("--note", default="", help="a line for the tables, such as the commit a build was made from")
    parser.add_argument("--out", type=Path, help="the file for the rows, a new one in results/ unless given")
    parser.add_argument("--real-screen", action="store_true",
                        help="also run the tools that need the screen you see: they take your mouse and keyboard")
    return parser.parse_args()


def chosen_tools(asked):
    found = agent.tools(dict(pair.split("=", 1) for pair in asked.exe))
    if asked.tools:
        unknown = set(asked.tools.split(",")) - set(found)
        if unknown:
            sys.exit(f"not in tools.toml, or not on this computer: {', '.join(sorted(unknown))}")
        found = {name: found[name] for name in asked.tools.split(",")}
    for name in [name for name, tool in found.items() if tool.get("needs_real_screen")]:
        if asked.real_screen:
            print(f"WARNING: {name} works on the screen you see. Its windows open there, and it takes your mouse and "
                  "keyboard until it is done. Leave the computer alone; Ctrl+C here ends the run.")
        else:
            print(f"{name}: it needs the screen you see, so it is skipped (--real-screen runs it)")
            del found[name]
    return found


def chosen_tasks(text):
    names = []
    for part in text.split(","):
        group = [name for name, task in tasks.TASKS.items() if task.group == part]
        if not group and part not in tasks.TASKS:
            sys.exit(f"no task and no group is called {part}")
        names += group or [part]
    return names


def turned(some, by):
    """`some` with the first `by` of them moved to the end."""
    by %= len(some) or 1
    return some[by:] + some[:by]


def turns(names, tools, number):
    """The runs of one round. The tool that goes first on a task moves on by one with every round, so over as many
    rounds as there are tools each goes first on it once. Neighbouring tasks start with different tools, and every
    other round takes the tasks from the last to the first."""
    order = []
    for name in names if number % 2 else names[::-1]:
        able = [tool for tool in tools if tasks.TASKS[name].group in tool["does"]]
        order += [(name, tool) for tool in turned(able, number + list(tasks.TASKS).index(name))]
    return order


def attempt(asked, tool, name, stream, app="Stockroom"):
    """The rows of one run: one, or two when the harness or the model's service failed and it was run again."""
    done = []
    while not done or (done[-1]["void"] and len(done) < 2):
        done.append(agent.one(tool, name, stream.with_name(f"{stream.name}{'-again' if done else ''}.jsonl"),
                              asked.model, asked.timeout, app, bool(tool.get("needs_real_screen"))))
    return done


def told(row):
    cost = "cost unknown" if row["cost_usd"] is None else f"${row['cost_usd']:.4f}"
    print(f"{row['round']} {row['task']} {row['tool']}: {'RIGHT' if row['right'] else 'wrong'}"
          f"{' VOID, ' + row['void'] if row['void'] else ''}, {row['calls']} calls, {row['tokens_read']} tokens, "
          f"{cost}, {row['seconds']} s {row['why']}", flush=True)


def run_tasks(asked, tools, names, streams, file):
    ended = []
    with stockroom.installed():
        for number in range(1, asked.rounds + 1):
            for name, tool in turns(names, list(tools.values()), number):
                if name in ended:
                    continue
                for row in attempt(asked, tool, name, streams / f"{name}-{tool['name']}-{number}"):
                    row = {"kind": "tasks", "round": number, **row}
                    rows.write(file, row)
                    told(row)
                if row["void"]:
                    ended.append(name)
                    print(f"{name} ends here: its run failed twice in a row, and not by the tool's doing.", flush=True)
    if ended:
        print(f"\nThese tasks ended early, with no result for the rounds that were left: {', '.join(ended)}.")


def at_once(jobs, workers):
    """What each of `jobs` gives, with at most `workers` of them going on at a time. It waits in short steps, since
    Windows tells Python of Ctrl+C only between two, and then ends the jobs before it goes on."""
    with futures.ThreadPoolExecutor(workers) as pool:
        going = [pool.submit(job) for job in jobs]
        try:
            while futures.wait(going, timeout=0.2).not_done:
                pass
        except KeyboardInterrupt:
            agent.STOP.set()
            for job in going:
                job.cancel()  # one that has not begun
            raise
    return [job.result() for job in going]


def run_together(asked, tools, names, streams, file):
    apps = stockroom.names(len(names))  # an app of its own for each job
    with stockroom.installed(len(names)):
        for number in range(1, asked.rounds + 1):
            for tool in turned(list(tools.values()), number):
                for way in turned(WAYS, number):
                    def job(name, app):
                        stream = streams / f"{name}-{tool['name']}-{way.replace(' ', '-')}-{number}"
                        return lambda: attempt(asked, tool, name, stream, app)
                    done = at_once([job(*pair) for pair in zip(names, apps)], 1 if way == WAYS[0] else len(names))
                    for row in (row for some in done for row in some):
                        row = {"kind": "together", "way": way, "round": number, **row}
                        rows.write(file, row)
                        told(row)


def run_steps(asked, tools, streams, file):
    import hidden
    tool, out, config = tools["offhand"], streams / "bench.json", streams / "offhand.toml"
    config.write_text("", encoding="utf-8")  # offhand's own defaults, and not what the person has set
    stockroom.build()
    for tab in TABS:
        stockroom.forget("Stockroom")
        with hidden.Desktop() as desktop:
            desktop.start([str(stockroom.program("Stockroom")), tab])
            until = time.monotonic() + 30
            while stockroom.held("Stockroom") is None and time.monotonic() < until:
                time.sleep(0.1)
            code, _ = agent.finished(desktop, [*tool["command"][:1], "bench", "--title", "Stockroom", "--json",
                                               "--runs", str(asked.rounds), "--config", str(config)], str(out), 300)
        said = json.loads(out.read_text(encoding="utf-8"))
        if code or not said["ok"]:
            sys.exit(f"offhand bench failed on the tab {tab}: {said.get('error')}")
        for step, times in said["data"]["millis"].items():
            rows.write(file, {"kind": "steps", "tool": "offhand", "tool_version": tool["version"],
                              "window": f"Stockroom, {tab}", "step": step, "times": asked.rounds,
                              "elements": said["data"]["snapshot"]["elements"],
                              "chars": said["data"]["snapshot"]["chars"], "millis": times,
                              "date": time.strftime("%Y-%m-%d")})
        print(tab, {step: times["median"] for step, times in said["data"]["millis"].items()}, flush=True)


def new_file(kind):
    stem, n = f"{time.strftime('%Y-%m-%d')}-{kind}", 1
    while (HERE / "results" / f"{stem}{'' if n == 1 else f'-{n}'}.jsonl").exists():
        n += 1
    return HERE / "results" / f"{stem}{'' if n == 1 else f'-{n}'}.jsonl"


def ready(asked, tools, names):
    """Serves the pages, and stops before the first run for whatever would make the runs worth nothing."""
    if asked.kind == "steps":
        return
    if any(tasks.TASKS[name].group == "pages" for name in names):
        threading.Thread(target=pages.serve().serve_forever, daemon=True).start()
    agent.harness()
    for name in names:
        tasks.pattern(name)
    for tool in tools.values():
        agent.check_denied(tool)
    for some in {sum(tasks.TASKS[name].group in tool["does"] for tool in tools.values()) for name in names} - {0}:
        if asked.rounds % some:
            print(f"With {asked.rounds} rounds, {some} tools cannot go first equally often: take a multiple of {some}.")


def main():
    asked = options()
    if sys.platform != "win32":
        sys.exit("The benchmarks run on Windows only.")
    stockroom.only_one()
    tools = chosen_tools(asked)
    if asked.kind == "steps" and "offhand" not in tools:
        sys.exit("`steps` times offhand, which is not on this computer")
    names = chosen_tasks(asked.tasks or ("s1,s2,s3,s4" if asked.kind == "together" else "stockroom,windows,pages"))
    if asked.kind == "together" and any(tasks.TASKS[name].group != "stockroom" for name in names):
        sys.exit("`together` takes tasks of the group stockroom: each job needs an app of its own")
    if asked.kind == "together":
        tools = {name: tool for name, tool in tools.items() if "stockroom" in tool["does"]}
    if not tools:
        sys.exit("no tool is left to run")
    ready(asked, tools, names)
    out = asked.out or new_file(asked.kind)
    streams = HERE / "streams" / out.stem
    streams.mkdir(parents=True, exist_ok=True)
    out.parent.mkdir(parents=True, exist_ok=True)
    with open(out, "x", encoding="utf-8", newline="\n") as file:
        rows.write(file, rows.machine(asked.note))
        if asked.kind == "tasks":
            run_tasks(asked, tools, names, streams, file)
        elif asked.kind == "together":
            run_together(asked, tools, names, streams, file)
        else:
            run_steps(asked, tools, streams, file)
    print(f"\nThe rows are in {out}. `python tables.py` puts the files of results/ into README.md.")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        sys.exit("\nStopped. What was started is ended, and the rows so far are kept.")
