# Benchmarks

The same tasks, on the same computer, with the same model, through different
tools that let an AI model work desktop apps. Run them yourself; the results we
publish are below, the ones offhand loses first.

## Run it

You need Windows 10 or 11, Python 3.11 or later, [Claude Code](https://code.claude.com)
signed in with an account or an API key, and the tools you want to compare on
your `PATH`. One that is missing is skipped. Nothing else is installed. In this
folder:

```sh
npm install -g agent-desktop agent-browser   # the other tools
python run.py tasks                          # one agent per task, each tool in turn
python run.py together                       # the same jobs one after another and all at once
python run.py steps                          # offhand's own steps, with no model
python tables.py                             # puts results/*.jsonl into this page
```

The agents run on your Claude account: 288 runs for `tasks` and 96 for
`together`, 6 rounds each. `--rounds` takes another number; with a multiple of
the number of tools, each goes first equally often on every task.
`--tasks s1,s2` or `--tasks stockroom` runs fewer, `--tools` picks tools,
`--exe offhand=C:\path\offhand.exe` tries another build. Leave the computer
alone for steady times. Ctrl+C ends the run and keeps the rows it has.

Nothing opens on your screen: each run has a hidden desktop of its own (only
`--real-screen` changes that). What a tool stores in a run, a new browser
profile among it, goes into a temporary folder that is removed after the run;
you are told if that fails. Of your environment the agents get a short list of
variables, `PASSED_ON` in [`agent.py`](agent.py): your sign-in to Claude, your
proxy and what Windows sets itself.

For as long as the benchmark lasts, the test app is listed in your Start menu
and under `HKEY_CURRENT_USER\...\App Paths`, which is how the tools find an app
by its name. If the benchmark is killed, `python stockroom.py remove` takes that
away; the folder `benchmark-…` it leaves in your temporary folder is yours to
delete, and may hold that run's browser profile. One benchmark runs at a time on
an account, and the pages need port 8765; `run.py` stops at the start when
either is taken.

## Results

<!-- tables.py writes from here -->

No run is published yet.

<!-- to here -->

## What is measured

- **Right or wrong**, by a rule and never by a model. The agent is told to put
  the answer alone on the last line, and that whole line must be the answer,
  with a few words before it at most ("Total: 5"). A reply that names it while
  saying what went wrong is refused.
  [`stockroom/`](stockroom/Stockroom.cs) is a small app of ours that writes what
  it holds to a file. A task there is right when the app also holds what was
  asked for and nothing else changed. Character Map, System Information and the
  web pages are judged by the last line, and by at least one call of the tool
  that did not fail. The tasks and their rules are in [`tasks.py`](tasks.py),
  replies that are taken and refused in [`test_tasks.py`](test_tasks.py).
- **Tokens and cost**, as Claude Code reports them. "New ones" were not read
  from the cache. Cost is the list price. A run that is stopped at its time limit
  reports none, so a sum with such a run says "at least".
- **Seconds** from the start of the agent to its end, and how many of them
  were spent waiting for the model.
- **Calls**, and those the tool answered with an error.

A run gets 180 seconds (`--timeout`). Running out of them is wrong. So is a tool
whose server does not start, and a request the model's service refuses for what
is in it. When the harness or the model's service fails by itself (too many
requests, an outage, no sign-in), the run counts for nobody and is tried once
more. A second failure in a row ends that task in `tasks`, and the tables name
it.

A cell holds the median of the right runs with the lowest and the highest. A
wrong run counts in "Right" and in the cost of one right answer, and not in the
medians: a tool that gives up early is not fast. We name a difference only when
each side has at least 3 right runs and **every** run of one side is below
**every** run of the other. Anything else is "no clear difference".

In `together`, a round counts for time and cost only when all its jobs were
right and none was tried again. The table says how many rounds that were.

Not measured: other models and harnesses, Linux and macOS, apps with a real
person's data in them, tools that need your real screen, and how much a tool
disturbs you while it works.

## What is unfair

For offhand:

- We wrote the tasks and the test app, and we make offhand.
- The agent reads every tool's description up front. It gets 58 tools of
  agent-desktop, 36 of agent-browser and 6 of offhand, so the others read far
  more tokens in each turn. A harness that loads tools only when they are needed
  would shrink that.
- agent-desktop is made for its command line and a skill file first; here it
  is used over MCP alone, as offhand is. It can do more, a drag among it, with
  `--headed` on the screen you see, which these runs do not use.
- agent-desktop is refused 17 tools: the clipboard, notifications, sandboxes and
  a few more (see [`tools.toml`](tools.toml)). No task needs them.
- offhand refuses an app that is already open somewhere else. Each job of
  `together` has a copy of the app under a name of its own, so that never shows.

Against offhand:

- offhand asks a person before it deletes, sends, pays or closes. Nobody is
  there to answer, so each question costs it 30 s and ends in a no, and it
  cannot do s12. That is how it is meant to work, and it counts as wrong.
- offhand types and clicks on its own desktop only while a small window shows
  it to a person. That window is there, on the hidden desktop, and costs time.

Both ways:

- On a hidden desktop agent-desktop's `launch` sees no window and waits 30 s,
  though the window is there. On the desktop a person sees, the same call took
  under 3 s (tried once, with a small window of ours). We therefore take
  **all** the time inside `launch` off its seconds, also the part it would need
  anyway, and add it to its time limit, up to as long again; each row says how
  much. Its first way to take a picture was seen to fail there too, and the
  second one takes longer; that time is not taken off.
- The model is one small model. A larger one makes fewer mistakes, costs more
  and may rank the tools otherwise.
- A page or a tool description that was sent before comes from the model's
  cache at a lower price. The tools take turns at going first on each task, so
  that it falls on each of them alike.
- Every run starts the agent, the tool, the app and the browser from nothing. In
  daily use one session does many tasks.
- A model may know an answer without looking, that the character set is Unicode
  for one. Outside the test app we see only that a call succeeded, not that the
  answer came from it.
- `together` gives every job a desktop of its own, also with a tool that has no
  such thing itself.

## Add a tool

Add a table to [`tools.toml`](tools.toml): its command, the tasks it can do,
and what it is denied and why. It must be an MCP server over standard input and
output. When it works only on the screen you see, set `needs_real_screen =
true`; it is then skipped unless you pass `--real-screen`.

## Your results disagree?

Good. Open an [issue](https://github.com/YrFnS/offhand/issues) or a pull
request with the file from `results/`, also when offhand loses. `run.py` leaves
out an answer that holds your user name, home path, machine name or an e-mail
address, and refuses to write them anywhere else a person could be named. Read
the answers once more before you send them. The raw messages in `streams/` stay
with you.

## Tests

```sh
python -m unittest discover benchmarks       # from the top folder; no model, any system
python benchmarks/tables.py --check          # the tables say what the rows say
```

CI could run these two as they are, on any of its systems; it does not yet.
