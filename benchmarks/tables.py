"""Writes the result tables of README.md from the rows in results/.

    python tables.py               writes them between the two marks
    python tables.py --check       writes nothing, and fails when they differ or
                                   when a row holds something personal

Every number in the tables comes from here. The rule for a difference: each side
has at least 3 right runs, and every one of them is below every one of the other
side. Anything else is "no clear difference"."""

import statistics
import sys
from pathlib import Path

import rows
import tasks

HERE = Path(__file__).resolve().parent
README, RESULTS = HERE / "README.md", HERE / "results"
MARKS = "<!-- tables.py writes from here -->", "<!-- to here -->"
OURS = "offhand"
NONE_YET = "No run is published yet."
FEWEST = 3
MEASURES = {"tokens_read": "Tokens read", "cost_usd": "Cost", "seconds": "Seconds"}
WAYS = ("one after another", "all at once")
# How a number of each kind is written.
FORMS = {"cost_usd": lambda value: f"{100 * value:.2f}", "seconds": lambda value: f"{value:.1f}",
         "model_seconds": lambda value: f"{value:.1f}"}


def spread(values, form=lambda value: f"{value:,.10g}"):
    """The median, with the lowest and the highest beside it."""
    values = [value for value in values if value is not None]
    if not values:
        return "–"
    middle = form(statistics.median(values))
    return middle if len(values) == 1 else f"{middle} ({form(min(values))} to {form(max(values))})"


def lower(mine, theirs):
    """Which side is lower by the rule above: -1 the first, 1 the second, 0 no clear difference."""
    if min(len(mine), len(theirs)) < FEWEST:
        return 0
    return -1 if max(mine) < min(theirs) else 1 if max(theirs) < min(mine) else 0


def table(heads, lines):
    clean = [[str(cell).replace("|", "\\|").replace("\n", " ") for cell in line] for line in lines]
    return "\n".join(["| " + " | ".join(line) + " |" for line in [heads, ["---"] * len(heads), *clean]])


def label(name):
    return f"{name}: {tasks.TASKS[name].what}" if name in tasks.TASKS else name


def of(runs, **wanted):
    return [run for run in runs if all(run[key] == value for key, value in wanted.items())]


def values(runs, key):
    """Of the right runs only: a run that gave up early is not a fast one."""
    return [run[key] for run in runs if run["right"] and run[key] is not None]


def added(runs, key):
    """The sum, and `at least` before it when some of the numbers are unknown: a run that was stopped has no cost."""
    known = [run[key] for run in runs if run[key] is not None]
    return sum(known), "" if len(known) == len(runs) else "at least "


def score(runs):
    return f"{sum(run['right'] for run in runs)} of {len(runs)}" if runs else "not run"


def in_order(runs, key):
    return list(dict.fromkeys(run[key] for run in runs))


def by_task(runs):
    names = in_order(runs, "task")
    return [name for name in tasks.TASKS if name in names] + [name for name in names if name not in tasks.TASKS]


def totals(runs):
    lines = []
    group = {name: task.group for name, task in tasks.TASKS.items()}
    for kind in dict.fromkeys(group.get(name, "other") for name in by_task(runs)):
        for tool in sorted(in_order(runs, "tool")):
            mine = [run for run in of(runs, tool=tool) if group.get(run["task"], "other") == kind]
            right = sum(run["right"] for run in mine)
            if mine:
                sums = [(FORMS[key], *added(mine, key)) for key in ("cost_usd", "seconds")]
                lines.append([kind, tool, score(mine),
                              *(least + form(total / right) if right else "–" for form, total, least in sums)])
    return table(["Tasks", "Tool", "Right", "Cents for one right answer", "Seconds for one right answer"], lines)


def each_task(runs):
    keys = ["calls", "failed_calls", "tokens_read", "tokens_new", "tokens_written", "cost_usd", "seconds",
            "model_seconds"]
    lines = []
    for name in by_task(runs):
        for tool in sorted(in_order(of(runs, task=name), "tool")):
            mine = of(runs, task=name, tool=tool)
            lines.append([label(name), tool, score(mine),
                          *(spread(values(mine, key), *([FORMS[key]] if key in FORMS else [])) for key in keys)])
    return table(["Task", "Tool", "Right", "Calls", "Failed calls", "Tokens read", "New ones", "Tokens written",
                  "Cents", "Seconds", "Waiting for the model"], lines)


def differences(runs):
    """offhand beside each other tool, one line per task: the words of a cell are the rule's."""
    lines = []
    for name in by_task(runs):
        mine = of(runs, task=name, tool=OURS)
        for tool in sorted(set(in_order(of(runs, task=name), "tool")) - {OURS}) if mine else []:
            theirs = of(runs, task=name, tool=tool)
            words = {-1: f"{OURS} lower", 0: "no clear difference", 1: f"{tool} lower"}
            lines.append([label(name), tool,
                          *(words[lower(values(mine, key), values(theirs, key))] for key in MEASURES)])
    return table(["Task", f"{OURS} beside", *MEASURES.values()], lines) if lines else ""


def losses(runs):
    """Where offhand did worse. Always printed, also when it is empty."""
    lines, few = [], 0
    for name in by_task(runs):
        mine = of(runs, task=name, tool=OURS)
        others = sorted(set(in_order(of(runs, task=name), "tool")) - {OURS})
        few += any(min(len(values(mine, "seconds")), len(values(of(runs, task=name, tool=tool), "seconds"))) < FEWEST
                   for tool in others if mine)
        if not all(run["right"] for run in mine):
            beside = ", ".join(f"{tool} {score(of(runs, task=name, tool=tool))}" for tool in others)
            lines.append([label(name), "wrong", score(mine) + " right", beside or "no other tool was run"])
        for tool in others if mine else []:
            for key, title in MEASURES.items():
                ours, theirs = values(mine, key), values(of(runs, task=name, tool=tool), key)
                if lower(ours, theirs) > 0:
                    form = [FORMS[key]] if key in FORMS else []
                    lines.append([label(name), f"{title.lower()}{' in cents' if key == 'cost_usd' else ''}",
                                  spread(ours, *form), f"{tool} {spread(theirs, *form)}"])
    told = table(["Task", "What", OURS, "Beside it"], lines) if lines else f"{OURS} lost nothing here, by the rule."
    if few:
        told += (f"\n\nOn {few} tasks one side had fewer than {FEWEST} right runs, so their cost, seconds and tokens "
                 "could not be compared.")
    return told


def mistakes(runs):
    counted = {}
    for run in runs:
        if not run["right"]:
            line = (label(run["task"]), run["tool"], run["why"])
            counted[line] = counted.get(line, 0) + 1
    ordered = sorted(counted.items(), key=lambda one: (by_task(runs).index(one[0][0].split(":")[0]), one[0][1]))
    return table(["Task", "Tool", "What was wrong", "Runs"], [[*line, count] for line, count in ordered])


def together(runs, void):
    """One round is a sum when the jobs took turns, and the slowest job when they ran at once. A round counts for time
    and cost only when all its jobs were right and none had to be run again: a job that gives up makes a round fast."""
    lines, words = [], []
    for tool in sorted(in_order(runs, "tool")):
        seconds, cost = {}, {}
        for way in WAYS:
            mine = of(runs, tool=tool, way=way)
            again = in_order(of(void, tool=tool, way=way), "round")
            rounds = {number: of(mine, round=number) for number in in_order(mine, "round")}
            good = [one for number, one in rounds.items() if number not in again and all(run["right"] for run in one)]
            add = max if way == WAYS[1] else sum
            seconds[way] = [add(run["seconds"] for run in one) for one in good]
            cost[way] = [sum(run["cost_usd"] for run in one) for one in good]
            lines.append([tool, way, len(in_order(mine, "task")), score(mine), f"{len(good)} of {len(rounds)}",
                          spread(seconds[way], FORMS["seconds"]), spread(cost[way], FORMS["cost_usd"])])
        for what, sides in (("the time", seconds), ("the cost", cost)):
            less = lower(sides[WAYS[1]], sides[WAYS[0]])
            words.append(f"{tool}, {what}: " + {-1: "all at once is lower", 1: "**all at once is higher, a loss**",
                                                0: "no clear difference"}[less] + ".")
    told = (table(["Tool", "The jobs ran", "Jobs", "Right", "Rounds with all right", "Seconds for all of them",
                   "Cents for all of them"], lines)
            + "\n\nSeconds and cents are of the rounds with all right.\n\n" + "\n".join(f"- {line}" for line in words))
    return told if all(run["right"] for run in runs) else f"{told}\n\n{mistakes(runs)}"


def given_up(void):
    """Which runs failed twice in a row, so that their task has no result there."""
    counted = {}
    for run in void:
        where = f"{run['task']} with {run['tool']} in round {run['round']}{', ' * ('way' in run)}{run.get('way', '')}"
        counted[where] = counted.get(where, 0) + 1
    twice = [where for where, times in counted.items() if times > 1]
    return f" Failed twice in a row, so without a result: {'; '.join(twice)}." if twice else ""


def steps(runs):
    names = in_order(runs, "step")
    lines = []
    for window in in_order(runs, "window"):
        mine = {run["step"]: run for run in of(runs, window=window)}
        one = next(iter(mine.values()))
        lines.append([window, f"{one['elements']:,}", f"{one['chars']:,}",
                      *("{median:.1f} ({fastest:.1f} to {slowest:.1f})".format(**mine[name]["millis"]) for name in names)])
    return table(["Window", "Elements", "Characters", *(f"`{name}`, ms" for name in names)], lines)


def section(path):
    head, runs = rows.read(path)
    void = [run for run in runs if run.get("void")]
    runs = [run for run in runs if not run.get("void")]
    of_kind = {kind: [run for run in runs if run["kind"] == kind] for kind in ("tasks", "together", "steps")}
    machine = head["machine"]
    asked = [run for run in runs if run["kind"] != "steps"]
    said = [f"### {head['date']}: {', '.join(kind for kind, some in of_kind.items() if some) or 'no run'}", "",
            f"Rows: [`{path.name}`](results/{path.name}). Windows {machine['windows']}; {machine['cpu']}, "
            f"{machine['threads']} threads; {machine['memory_gb']} GB of memory, {machine['memory_free_gb']} free; "
            f"the processor was {machine['cpu_busy_percent']} % busy at the start.",
            "Tools: " + ", ".join(sorted({f"{run['tool']} {run['tool_version']}" for run in runs})) + "."]
    if asked:
        said.append(f"Model: {', '.join(in_order(asked, 'model'))}, through {', '.join(in_order(asked, 'harness'))}.")
    if head.get("note"):
        said.append(f"Note: {head['note']}")
    for tool in sorted({run["tool"] for run in asked}):
        waits = [run["hidden_wait_seconds"] for run in of(asked, tool=tool)]
        if any(waits):
            said.append(f"The seconds of {tool} leave out {spread(waits, FORMS['seconds'])} s a run, spent in calls that "
                        "wait for nothing when the desktop is hidden (see What is unfair).")
    if void:
        said.append(f"The harness or the model's service failed in {len(void)} runs, which are not counted. Such a run is "
                    "tried once more." + given_up(void))
    if of_kind["tasks"]:
        some = of_kind["tasks"]
        said += ["", f"**Where {OURS} lost**", "", losses(some), "", "**In all**", "", totals(some)]
        if differences(some):
            said += ["", "**Is there a difference?**", "", differences(some)]
        said += ["", "**Each task** (median of the right runs, lowest to highest)", "", each_task(some)]
        if not all(run["right"] for run in some):
            said += ["", "**What was wrong**", "", mistakes(some)]
    if of_kind["together"]:
        said += ["", "**Several agents**", "", together(of_kind["together"], void)]
    if of_kind["steps"]:
        said += ["", f"**{OURS}'s own steps, no model** (median, fastest to slowest)", "", steps(of_kind["steps"])]
    return "\n".join(said)


def written(readme, files):
    """`readme` with everything between the two marks made anew."""
    before, rest = readme.split(MARKS[0])
    _, after = rest.split(MARKS[1])
    body = "\n\n".join(section(path) for path in sorted(files, reverse=True)) or NONE_YET
    return f"{before}{MARKS[0]}\n\n{body}\n\n{MARKS[1]}{after}"


def main():
    files = sorted(RESULTS.glob("*.jsonl"))
    for path in files:
        for line in [rows.read(path)[0], *rows.read(path)[1]]:
            rows.check(line)
    now = README.read_text(encoding="utf-8")
    new = written(now, files)
    if "--check" in sys.argv[1:]:
        sys.exit("README.md does not say what the rows say: run `python tables.py`" if new != now else 0)
    README.write_text(new, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
