# offhand

Let an AI agent use your computer while you keep using it.

offhand is a small, self-contained desktop-control tool for Windows, Linux and
macOS. Your own agent (Claude Code, Codex, Gemini CLI, OpenCode or anything
else that speaks MCP) reads the screen through the accessibility tree and acts
through offhand. No bundled model, no account, no hosted service.

**Status: pre-alpha; v0.1.0 is the first release.** On Windows offhand reads
a window through the accessibility tree, saves screenshots and acts on one
window, from the command line or as an MCP server: in background mode behind
the window you are using, in drive mode with the real mouse and keyboard, or
in background mode on a desktop of the agent's own, which your screen is never
switched to and a small window shows you. There the agent opens its own apps,
and a web address in Edge on a profile folder of offhand's own. Most of it has
run on test windows only: Character Map, a test form and a few web pages. In
drive mode, clicks, typing and keys have been seen to run
through the server, and a move and a click from the command line. Six more
commands toggle, check, uncheck, expand, collapse and select an element: the
actions under them have been seen to work on test windows, and the commands
have not yet run from the command line or the server on a real window.
`offhand mcp --read-only` is a server with only the two tools that change
nothing, `observe` and `status`; it has run in tests only.
`offhand run "task"` is the first slice of offhand's own loop: it reads a
window, asks a model and runs the command lines it answers with, until the
task is done or a limit stops it. Its model is a file of replies written by
hand (`--script`), or your own Claude Code or Codex CLI once the config file
names it (`[harness] name = "claude"` or `"codex"`): offhand then starts
`claude` or `codex` for each reply, held to answering with text, and sends it
the task and the window's text. Codex is held to text by the options of its
version 0.179.0. Its model is still shown two tools, `exec` and `wait`, and
calls them at times: offhand passes such a call over only when Codex itself
has said, before the turn, that the two are off and fail closed, which rests
on Codex's statement and not on a result offhand can see. Anything else that
Codex says it does and that is not its model's message ends the run, on any
version: a tool of a later version may have started by then. Codex also sends
its model the `AGENTS.md` of your Codex folder, and the `SKILL.md` of some of
your own skills (which ones was not determined) when the task or the
window's text holds `$` and the skill's name: it has no option that leaves
these two out.
offhand passes its environment on, so your `CODEX_HOME` and `CODEX_API_KEY`
choose the Codex folder and the account.
With `[harness] name = "opencode"` the model is your OpenCode, which offhand
starts once and asks over the Agent Client Protocol (ACP), in one session for
the whole run. offhand tells it through OpenCode's own settings to deny every
tool, and ends the run at the first word of one, but the protocol cannot take
a tool away: one that OpenCode runs all the same has started by then. Your own
settings, plugins and `AGENTS.md` of OpenCode still load. This is written from
the public specification and tested against a stand-in only: no real OpenCode
has answered it yet.
Claude Code, Codex and OpenCode each ask their service on the account they
are signed in to, which may be a subscription. Whether the terms of your plan
allow a program such as offhand to start them is yours to check:
[`docs/harness-terms.md`](docs/harness-terms.md) holds what each vendor's own
pages said of it. The path the vendors name for a program is a key of your own.
The model can also be an HTTP endpoint that answers as OpenAI's
chat-completions API does, a hosted service or a model server on your own
computer, once the config file names it (`[harness] name =
"openai-compatible"`, with `base_url`, `model`, and `key_env`, the name of
the environment variable that holds your key, which is never written in
the config file; the name must begin with `OFFHAND_`, as in
`OFFHAND_MODEL_KEY`): offhand then sends the task and the window's text to that
host and no other. This is built and tested against a stand-in on the same
computer only: no real endpoint has answered it yet. `name = "anthropic"`
is the same with Anthropic's Messages API and your own key: it needs `model`
and `key_env`, and no `base_url`. `name = "vendor"` takes a service that
offhand knows the address of, with its model in one line (`model =
"openai:<model>"`; also `anthropic`, `gemini`, `groq`, `mistral` and
`openrouter`). Its key is in `key_env`, or on Linux and macOS in the file
`key_file` names, one line `openai = <your key>` for each service: offhand
takes no key from a file that others than you can open. For each of the three,
`key_store = true` takes the key from the key store of your system instead,
where `offhand key set` puts it (see [Your key](#your-key-in-the-systems-key-store)). With no script, no
harness and no endpoint named, it asks nobody.
Before a run sends anything of your screen to a harness or an endpoint for the
first time, offhand asks you in a dialog of its own. It names the service: the
host the text goes to and the model, or the harness, which sends it on to the
service it is signed in to. Only your yes there lets the run go on, and it is
kept (see [Privacy](#privacy)), so a later run with the same service does not
ask. Another host, another port of the same one or another harness asks again;
another model at the same host does not. A no, or no answer in time, ends the
run before anything is sent, and the next run asks again. No option, setting or
variable answers the question, so the first run with a service must be started
where you can answer it, and with `run.max_questions = 0` it cannot start. A
run with `--script` sends nothing and asks nothing. `offhand mcp` and `offhand
act` do not ask this: there offhand sends nothing to a service itself, and what
it reads goes to the program that called it.
Where an endpoint's reply says how many tokens it cost, the run says the sum
in a line before the last one, which says how it ended, as the tokens the
model was sent and the tokens it wrote; `--json` and `--json-lines` hold it in `end`, as
`input_tokens`, `output_tokens` and `counted_steps`, the number of steps it is
the sum of. A reply that says none is not counted, and no 0 stands for it;
neither is a step that asked more than once when one of its replies said
none or one of its requests got no answer (broke off or ran out of time;
an answer with an error status costs nothing and is passed over). The replies of a script and of a
harness say none, and neither does a
chat-completions endpoint that is asked piece by piece
(`run.lines_as_they_arrive`) unless it sends its counts unasked. Like the
endpoint itself, this has met a stand-in only. On Linux
(X11) offhand lists the windows, apps and displays, reads a window through
the accessibility bus, saves a screenshot of a display or a window, and acts
on a window in background and drive mode; under XWayland drive mode is
refused. A window that another one covers gives a
screenshot only where the X server keeps a picture of it, as it does under a
compositing manager; elsewhere offhand says that it cannot. The screenshot of
a window whose app has not drawn, as when it hangs, can hold pixels of a
window that was in front of it: offhand cannot tell them from the app's own.
It has run on GTK 3 test windows, LibreOffice and Chromium on a virtual display;
on a real desktop only `offhand doctor` and offhand's own question window have.
Chromium lists a page only when it is started with
`--force-renderer-accessibility`. macOS has no
platform yet: there offhand shows a dry run and reads no window.
[`PLAN.md`](PLAN.md) says what works on each system,
[`docs/limits.md`](docs/limits.md) what offhand cannot do by design, and the
[issues](https://github.com/YrFnS/offhand/issues) what is open.

## Install

A release on the [releases page](https://github.com/YrFnS/offhand/releases)
holds one archive for Windows
(`offhand-<version>-x86_64-pc-windows-msvc.zip`), one for Linux
(`offhand-<version>-x86_64-unknown-linux-gnu.tar.gz`) and a `SHA256SUMS`
file; macOS has none. A release after v0.1.0 also has the two for a computer
with an ARM64 processor, whose names say `aarch64` in place of `x86_64`.
Download the archive for your system and `SHA256SUMS` into one folder, and check
the archive there before you unpack it.

PowerShell prints the line of `SHA256SUMS` that names the archive, and
nothing when the archive is not the one that was released:

```powershell
Select-String (Get-FileHash offhand-*.zip).Hash SHA256SUMS
```

`sh` prints the archive's name and `OK`:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

Unpack the archive, put `offhand` (`offhand.exe` on Windows) in a folder on
your `PATH` and run `offhand doctor`: it says what offhand can do on this
computer and what is missing.

Then run `offhand setup`, or `offhand` alone. It says in plain words what works
here, looks for the settings files of Claude Code, Codex, Cursor and OpenCode,
and shows for each the lines that let that agent use offhand. It adds them only
when you type `y`, and changes nothing else in the file. The agent then starts
offhand in background mode; `offhand setup --mode auto` lets it use your mouse
and keyboard too. For another agent, `offhand mcp --print-config` prints what to
paste. Claude Code and Codex have connected to the server with these lines and
finished small tasks. Nobody has loaded them in Cursor or OpenCode yet, so
those two are untested.

The other route is to build it, with [Rust](https://rustup.rs) installed:

```sh
git clone https://github.com/YrFnS/offhand
cd offhand
cargo install --path crates/offhand --locked
```

On Linux the build also needs a C compiler, `perl` and `make`: it builds
OpenSSL into the binary, for the connection to a model endpoint you name,
so that the binary needs no OpenSSL installed.

## Try it

```sh
cargo run -- act "click #3" "key alt+f4" 'open "https://example.com"'
```

Dry-run prints each command with the safety gate's verdict and does nothing:

```text
dry-run on the person's desktop: nothing was done
no screen was read: a name in a line was checked, and no other label or password field
  allow    click #3
  confirm  key alt+f4    (`alt+f4` is a risk shortcut)
  allow    open "https://example.com"
```

A line names its element by the number `offhand observe` printed, or by its
name, which is looked up when the line runs. So one command can open an app on
the agent's own desktop, work in it and print what you asked for:

```sh
offhand act --mode background --desktop own --app "Character Map" --text "copy" \
  'open "Character Map"' 'wait "Characters to copy"' 'click "Select"'
```

With `--json` a command prints one JSON object in place of the text, for a
script. Its `ok` is true exactly when the command ends with 0. A command that
ends with 1 and still has something to show says `"ok": false` and keeps it in
`data`: the checks of `doctor` when one is a problem, the batch of `act` that a
line stopped, the window of `observe` whose picture was not written, the
answers of `models` when a question got none, and a task that `run` did not
get done. A command that could do nothing has an `error` with a `code` and a
`message` in place of `data`.

## Modes

- **dry-run**: shows what would happen and does nothing.
- **background**: works inside one app while your mouse and keyboard stay
  yours.
- **auto**: works behind your windows as background does, and uses the real
  mouse and keyboard only for a step that cannot be done that way, and only
  while the app's window is in front. Two steps can put a window there:
  `open` and `window front`. Your own mouse or keyboard pauses all of this
  but the work in a window behind the one you use.
- **drive**: takes the real mouse and keyboard.
- **guide**: does nothing for you and shows you where. The agent reads the
  window and draws circles, boxes, arrows and notes over it; you do the
  clicking. Clicks go through the shapes, and every line that acts is refused.

In auto mode the setting `allow` under `[drive]` in the config file says
whether the real mouse and keyboard may be used: `"always"` (the default),
`"ask"`, which asks you once in each session, or `"never"`. It is read when a
session starts. It never approves a step that sends, deletes, pays or signs
in: those still ask you each time, but for a button that sends (see below). An
agent that can edit the config file can
change it, and the default mode too; if that worries you, start offhand with
`--mode background`, which never uses them whatever the file says.

When you allow the same Send button a second time in one session, offhand asks
whether the agent may press it unasked for the next 30 minutes. A no keeps it
asking each time. offhand does not see what is sent or to whom, so say no where
that matters. `send_minutes` under `[safety]` sets the time, and `0` never asks
this. It is for a button that says only that it sends, as "Send" or
"Send message", and never "Send payment".

To leave the computer while an agent talks to somebody for you, answer first. On
Windows, with the chat open, run this in a terminal and leave it open:

```
offhand allow --app "Slack" --minutes 120
```

A box asks you whether agents may press Send in that window for that time. After
a yes no session asks before that Send, also one that starts later. Paying and
deleting still ask. The yes ends with the time, with Ctrl+C in that terminal, with
the stop key, and when the window closes.

To see what an agent does on your desktop, turn on the marks in the config file:

```toml
[marks]
next_action = true  # a frame around the element, before a line acts on it
state = true        # a bar that says what the session does and which key stops it
```

`before_millis` says how long the frame stands before the line runs, and
`corner` where the bar is. Clicks go through both, and no picture that offhand
takes shows them. Both are off by default.

One message to or from `offhand mcp` holds at most 1 MiB, which no setting
changes. A longer one from the client is refused. A picture is made smaller
until its reply fits, and the text of a window that is longer still is cut,
with a line that says so.

## Your desktop and the agent's own

In background mode an agent works behind your windows, or on a desktop of its
own on Windows and on Linux. `--desktop` says which, and so does `default_desktop` in the
config file. For a server that reaches both, print its entry for your harness
with:

```sh
offhand mcp --print-config --mode background --desktop both
```

The agent then finds an app you have open and works in it behind your windows,
and opens apps of its own on its own desktop. Each answer says which desktop a
window is on. On your desktop it may do what the server's mode allows, and in
background mode that is never your pointer, your keyboard or your clipboard.
On its own desktop it works as in background mode, whatever the server's is.
It is one agent: one stop, from you or from it, holds on both, and
`limits.session_lines` counts the lines of both together. When one desktop
hangs or cannot be made, the other still works.

On Linux that desktop is an X server without a screen. offhand starts the
`Xvfb` it finds installed, with a session bus (`dbus-daemon`) and an
accessibility bus of its own, and ends all of it with the session. It installs
nothing: `offhand doctor` says what is missing. The small window in a corner of
your display shows you what happens there, as on Windows, and clicks go through
it. `screen_width` and
`screen_height` under `[own_desktop]` in the config file set its size.

## A client that asks over HTTP

A harness starts `offhand mcp` itself and talks to it over standard input. For
one that only takes an address, start the server yourself:

```sh
offhand mcp --mode background --http 7878
```

It serves `http://127.0.0.1:7878/mcp`, which no other computer reaches, and
answers only a client that sends the header `Authorization: Bearer <token>`.
offhand makes the token at the first start, keeps it in `.offhand/mcp-token` in
your home folder, which nobody else can open, and says where it is, never what
it is. Delete the file to have a new one. A web page in your browser is not let
in, with or without the token. For Claude Code:

```sh
claude mcp add --transport http offhand http://127.0.0.1:7878/mcp \
  --header "Authorization: Bearer $(cat ~/.offhand/mcp-token)"
```

It is one session for one client, as over standard input, and what stops one
stops the other. When the client ends the session the server ends too; start it
again for the next.

## From another program

A program that is not a harness can have offhand in itself, as a C library:

```sh
cargo build --release -p offhand-c
```

makes `liboffhand_c.so` (`offhand_c.dll` on Windows) in `target/release`.
[`offhand.h`](crates/c/include/offhand.h) says what each call does, and
[`save.c`](crates/c/examples/save.c) reads a window and presses a button in it:

```c
offhand_open("background", "person", NULL, "my program", &session, &answer);
offhand_observe(session, "Text Editor", &snapshot, &answer);
offhand_act(session, &snapshot, "click \"Save\"", &answer);
```

It is a session of `offhand mcp` inside that program, so the modes, the
questions to you, the stop key and the list of agents hold there too. No release
has the library yet.

## Keep an app from the agent

`[apps]` in the config file names the apps an agent is not shown, as
`offhand apps` lists them:

```toml
[apps]
hidden = ["KeePassXC", "signal-desktop"]
```

Their windows are in no list, reading, picture or answer, and neither is what
they notify of on the agent's own desktop. No line closes them, `open` starts
none of them, and no address or folder is opened that would go to one. A window whose
app the system will not name is left out with them, and no picture of a whole
display is taken, since it could show one. `only = "firefox"` turns it round:
the agent then has that one app and no other. An agent that can edit the config
file can change this too.

## Several windows in one task

An agent that works through `offhand mcp` can take a task from one app to
another: it looks at one window, then names the other, and names the first
again to go back. So it can read a value in one app and set it in the next.
It works in one window at a time, the one it looked at last or has just
opened, and a line meant for an earlier look is refused, whichever window that
was. The person's stop and the pause hold for all its windows, and a risky
line is asked about in whichever window it runs.
A session has at most 8 windows at a time on each desktop. `session_windows`
under `[limits]` in the config file changes that, and 1 keeps it to the first
one.

## Several agents at once

Each agent runs an offhand of its own, `offhand mcp`, `offhand run` or
`offhand act`, and those that can act know of each other:

- A window belongs to the first agent that acts on it, until its session
  ends. Another agent's lines on it are refused, and it is told who works it.
  You can use the window all the same.
- `offhand agents` lists who is at work, and in which windows.
- `offhand stop 2` stops the agent with that number and `offhand stop --all`
  every one, for good, as the stop key does: nothing the agent does lifts it.
  A number passes to a later agent, so a program adds `--id` with the id from
  `offhand agents --json`: another agent with the number is then left alone.
  Each run of `offhand act` is an agent of its own, so there a stop ends that
  run, and the next one is a new agent.
- An agent of which nothing but its number can be read is listed as
  `unknown`. If one cannot be stopped, `offhand stop` fails and says which,
  and the stop key still works.
- Both commands also work with a config file that has an error in it, and say
  so. If the file is not even TOML they look in the default folder and name it.

`offhand-panel` is a window with the same list, a Stop beside each agent and
one for all of them. A release after v0.1.0 has it in its archive, with the
notices of the libraries it is made with (`offhand-panel-notices.txt`): keep it
beside `offhand`. On Linux it needs fontconfig, which a desktop has. To build it
yourself, run `cargo build --release` in the folder [`app`](app), which on Linux
needs fontconfig's development files (`libfontconfig1-dev` on Ubuntu).

Below the list the window starts a task of your own. Type it into Task and
press Start task: the window runs `offhand run` on it. Enter in the field starts
nothing. Mode is `dry-run`, `background`, `auto` or `drive`, or what the config
file says, and everything else comes from the config file. A task in
`background`, `auto` or `drive` mode on your own desktop needs the name of the
app it works in, in App. Stop task stops the task with `offhand stop` when it is
in the list, and ends its program when it is not, as with a dry run. When the
task has ended, the window shows its exit code and the last line offhand
printed.

On Windows the program also has an icon in the notification area. Closing the
window hides it there, and the program stays behind the icon, with a task of
the window still running. A click on the icon brings the window back. Its menu
has Show the window, Stop all and Quit, and nothing in it starts a task. Stop
all is that of the window; when the window has a task of its own, it also
brings the window back, where that task has its Stop. Quit stops a task of the
window first, and ends the program when the task has ended and every Stop that
is under way has answered. A Stop that did not stop keeps the program, and
brings the window back to say so. A task that ends behind the icon with another
exit code than 0 brings the window back too. A window that comes back gives its
keys to no button until you move to one, and Start task gives them up once it
is pressed. Windows may keep the icon in the overflow of the notification area,
and has none while Explorer is not running:
[`docs/limits.md`](docs/limits.md#windows) says how a task is stopped then. On
Linux there is no icon: closing the window stops its task first, and then ends
the program.

The words of that window are English, and its columns run from left to right in
every language: it has no translation yet, and no mirrored layout for a language
that reads from right to left. A title in Arabic or Hebrew shows in its own
order. Each row and each button has a label for screen readers, but nobody has
used the window with one.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg)](https://slint.dev)

In drive mode agents share the one mouse and keyboard, and nothing makes them
take turns. To work side by side on Windows, give each a desktop of its own in
background mode.

The list is a few small files in `.offhand/agents` in your home folder, or
the folder `folder` names under `[agents]` in the config file. Agents that do
not share that folder do not know of each other. One that cannot use it can
read and does not act: every line that acts is refused, with the reason, until
the folder works or the config names another. On Linux and macOS a folder that
others can write to is refused as well.

On a desktop of its own each agent also has a browser of its own, and one of
them has the sign-ins that are kept. The first agent to open a web page gets
the profile folder `browser` in `%LOCALAPPDATA%\offhand`: what it signs in to
stays there for the next agent that gets it. Any other agent at work meanwhile
gets an empty profile folder, signed in nowhere, and the answer to its first
`open` of the browser says so. What is in that folder is
deleted when its session ends or, if it was killed, once another agent opens a
browser; a file saved anywhere else is not. Under `[browser]` in the config
file `profile` names another folder, `keep_profile = false` deletes what is in
the first one too, and `max_profiles` (8) is how many agents can have a browser
at once.

## Teach your agent

`offhand skill` prints the skill file that ships in the binary: the loop, the
modes, each command and each error code, for an agent that has never seen
offhand. It writes no file, so redirect it to where your agent keeps its
skills, in a folder named `offhand`. For Claude Code that is:

```sh
mkdir -p ~/.claude/skills/offhand && offhand skill > ~/.claude/skills/offhand/SKILL.md
```

Windows PowerShell 5 writes such a file as UTF-16: use PowerShell 7 or `cmd`
there.

## Your key in the system's key store

```sh
offhand key set openai
```

asks for the key of your model service, shows nothing of what you type, and puts
it into Credential Manager on Windows or the Secret Service on Linux (GNOME
Keyring, KWallet). In place of `openai` it takes any service offhand knows, or
the host of another one. Then the config file needs no variable and no file:

```toml
[harness]
name = "vendor"
model = "openai:<model>"
key_store = true
```

The key is stored for the host it goes to, so a config file that names another
host gets no key. `offhand key remove openai` removes it.

## Privacy

offhand opens no network connection but the one you set up: no telemetry, no
crash reports, no update check. It listens for none either, but with
`offhand mcp --http`, and then for this computer alone. The one it opens is `offhand run` with `[harness]
name = "openai-compatible"`, `"anthropic"` or `"vendor"` in the config file,
off unless you write it there: the task and the window's text then go to the
endpoint at `base_url`, or to Anthropic's own API for `"anthropic"` with no
`base_url` and that of the service `model` names for `"vendor"` (and
`offhand models` asks it for its list of models and for one word, and sends
nothing of the screen), over `https`, or `http` when the host is this
computer itself. With `pictures = true` under `[harness]` a picture of the
window goes with them when the window has little to read, but not of a window
in which offhand found a field for a password or a payment card, or which it
knows it did not read whole. They go to that host alone: offhand follows no redirect and
takes no proxy from the environment. Your key is read from the environment
variable `key_env` names, for `"vendor"` from your own `key_file`, or with
`key_store` from the key store of your system, and
goes in the one header of that request that is for a key (`Authorization`,
or `x-api-key` for `"anthropic"`); offhand writes it into no file and no
log, and prints it nowhere itself.
The variable's name must begin with `OFFHAND_`, so the config file can
point at a key you made for offhand and at no other secret your
environment holds. An endpoint may say a key back in its answer, so while
a key is sent an error shows the status of the answer and none of its
text. The reply itself, the lines the endpoint gives as the model, is
shown and run as any model's reply is. The config file decides which host
the text and that key go to, so an agent that can edit it can change that,
and offhand does not ask you first. What this does not stop: on Linux the
certificates it trusts follow `SSL_CERT_FILE` and `SSL_CERT_DIR` of
offhand's own environment (read in the source of the TLS crate, not run);
`http://localhost` goes wherever the system resolves that name; and a stop
does not cancel a request that is already being sent, it only never reads
the answer.
Otherwise what it reads from the screen goes to the program that ran it.
The files it writes are the picture you name with
`offhand screenshot --out` or `offhand observe --screenshot`, and, while an
agent is at work, its entry in the list of agents: the client's name, the
mode, and the app and title of its windows, but no task, no text it types and
no command. The entry goes when the agent ends, or after a crash when the list
is next read. `offhand mcp --http` also makes the file of its token, which stays
until you delete it.

Three things can stay after a run:

- **The profile of the agent's own browser** (Windows): the sign-ins,
  cookies, history and cache of the browser the agent opens on its own
  desktop, never those of yours. It is the folder `browser` in
  `%LOCALAPPDATA%\offhand`, or the one `profile` names under `[browser]`.
  With `keep_profile = false` there it is emptied after each session. To
  delete it, delete the folder while no agent is at work; offhand makes it
  again when it needs one.
- **A session with a name**, only when the agent gave its session one so that a
  later server can go on with it. It holds the name, the app of each window, the
  numbers the system knows the windows and their processes by, and how many
  lines the session ran: no title, no text and no command. It is
  `session-<name>.json` in the folder of the list of agents, and goes with its
  windows: once they are closed, when names are listed next. A stop by you ends
  it at once. To delete it, delete the file and the `.lock` beside it.
- **The timing log of `offhand run`**, which is off unless you write
  `log = true` under `[timing]`. It holds how long each step took, which
  commands ran and, where the model's service says it, how many tokens the
  step cost, and no text of the screen, the model or the task. It is
  `timing.jsonl` beside the config file, or the file `file` names there, and
  it grows with each run until you delete it.
- **The history of `offhand run`**, which is off unless you write
  `history = true` under `[run]`. It holds a line for each task that ended:
  when, the task in your words, the mode, how it ended, how many steps it took
  and how long, and no text of the screen or the model. A password you write
  into a task is in it too. It is `history.jsonl` beside the config file, or the
  file `history_file` names there. `offhand history` lists it, and `offhand
  history --delete` deletes the file.

- **The services you said yes to**, once `offhand run` has asked you before it
  sent your screen to one for the first time. It holds one line for each: the
  host, with its port where your config file writes one, or the name of the
  harness, and nothing else. It is `services.jsonl` in the folder `.offhand` of
  your home folder, wherever the config file is. Delete a line, or the file,
  and offhand asks again.

offhand keeps no other log, cache or history. The network half is
checked on every push: [`deny.toml`](deny.toml) bans network, telemetry and
crash-report crates, but for one HTTP client under the binary alone, and
[`network_rules.rs`](crates/core/tests/network_rules.rs) fails when offhand's
own code names a network API outside the files it lists. One of them names
that client, for the endpoint above, and the test holds it to the two names
it shows other files; it reads text, so it is a guard and no proof. The
others open or
listen on a socket of the same computer: `offhand mcp --http` listens on
127.0.0.1, and on Linux offhand reaches the X
server, the session bus and the accessibility bus through their Unix
sockets, never over the network, and refuses a `DISPLAY` that names a host
and a bus address that names anything but a Unix socket. `offhand allow` answers other
offhands of the same computer over a named pipe that refuses every other computer.

## Benchmarks

[`benchmarks/`](benchmarks/README.md) gives offhand and other tools the same
tasks and compares cost, speed and whether the result is right. Run it on your
own PC; what offhand loses is listed first.

## Prior art

offhand follows OpenAI's Skydive and learns from the open projects that came
before it: [agent-desktop](https://github.com/vercel-labs/agent-desktop),
[DeskDive](https://github.com/lymvista/DeskDive),
[Freefall](https://github.com/walidboulanouar/freefall),
[Glide](https://github.com/kendrekaran/glide) and
[PandaDive](https://github.com/aicodeking/PandaDive). `PLAN.md` names the
source of each feature.

offhand is not affiliated with OpenAI or any model provider.

## Contributing

Read [`AGENTS.md`](AGENTS.md) first; it holds the rules for people and agents
alike.

## License

[Apache-2.0](LICENSE).
