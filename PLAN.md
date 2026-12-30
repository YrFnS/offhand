# Plan

offhand lets an AI agent use a computer while its person keeps using it. This
file holds the goal, the order of work, the decisions and what works on each
system.

**Open work is in the [issues](https://github.com/YrFnS/offhand/issues)**:
faults, features, choices for the owner and tests that nobody has run. Their
milestones give the order:
[Now](https://github.com/YrFnS/offhand/milestone/1),
[Next](https://github.com/YrFnS/offhand/milestone/2) and
[Later](https://github.com/YrFnS/offhand/milestone/3). A gap in a safety rule is
reported in private ([`SECURITY.md`](SECURITY.md)). What offhand cannot do by
design is in [`docs/limits.md`](docs/limits.md).

Until 2026-12-25 this file also held every open question and an account of each
run. Those are in its Git history, and an account of a run belongs in a pull
request.

Status: pre-alpha. The first release is v0.1.0, with one archive for Windows and
one for Linux.

## Order of work

The project owner's order. It comes before the order of the milestones until its
last step is done.

1. A real model drives offhand on Windows. Done.
2. A browser on the agent's own desktop, on a profile of offhand's own. Done.
3. Speed of a reply. The start-up cost is gone (`harness.standby`). Lines can run
   while the reply still streams (`run.lines_as_they_arrive`), which no real
   model was timed with yet ([#190](https://github.com/YrFnS/offhand/issues/190)).
4. A first release. Done: v0.1.0.
5. Daily use on the owner's own tasks, and a published comparison with the
   reference projects, losses included ([#175](https://github.com/YrFnS/offhand/issues/175)).
6. The whole of the Windows desktop as a person uses it: every kind of control,
   dialog, list and click, with fewer calls. The issues under
   [Now](https://github.com/YrFnS/offhand/milestone/1) are the next part of it.
7. Several agents on one computer. Done.

A fault that a run shows becomes an issue, and is fixed as the work goes on.
`CONTRIBUTING.md` comes with the first outside pull request.

## Decisions

v1 is the core loop that the person's harness drives, v2 is offhand's own loop and
app window, and v3 is what comes on demand.

| Topic | Choice |
| --- | --- |
| Language | Rust. The CLI and MCP server are one self-contained binary per OS; the v2 app window is a second program (see App window) |
| License | Apache-2.0 |
| Layout | Cargo workspace: `core`, one platform crate per OS, and the `offhand` binary; beside it `app`, the app window, a workspace of its own with its own lock file and `deny.toml` |
| Brain | None shipped. v1: the user's harness drives offhand over MCP. v2: the user's own key, or their CLI harness. No hosted model service is a default: the person names the service before any screen content is sent to it |
| Perception | Accessibility tree first (UI Automation, AT-SPI, AX), screenshot as fallback. The owner's decision of 2026-12-28: the `observe` of `offhand mcp` adds a picture by itself when a window has fewer than `screenshot.few_elements` usable elements (10, those of the window's frame counted) |
| Action format | One command per line, run in order |
| Modes | dry-run (default), background, auto, drive, guide. Auto takes real input only for a line background cannot do. The owner's decision of 2026-12-23: whether it may is a setting, `drive.allow`, and the default is `always` |
| A yes that lasts | The owner's choice of 2026-12-26, after a task in a chat app asked before every message: the second yes to one Send button in a session offers to let it be pressed unasked for `safety.send_minutes` (30, and 0 for never). Deleting, paying and signing in ask each time |
| The question on Windows | The owner's decision of 2026-12-29: the question is a window of offhand's own that stays on top, never takes the keyboard, and is answered only by a click of the real mouse at the machine. No key answers it, Esc included; the person cannot move it; touch, a pen and a click that a program sends do not answer it, except from a driver or a program that Windows lets send input as the machine's own (UIAccess), as some tools for assistance and remote control are; a click through Remote Desktop was not run. One question is shown at a time. The message box of Windows it replaces often opened behind the window in use, where an unseen question got no answer and the line was refused |
| A yes given ahead | The owner's choice of 2026-12-26, for a task that sends while they are away: `offhand allow` asks for one window and a time, and holds the yes in its own memory, which sessions ask it for over a named pipe. A file in its place could be written by the agent it is about. Windows only: on Linux no page gives its address, so a chat in a browser could not be covered |
| A click on Close | The owner's decision of 2026-12-28: a click on a Close button asks the person, on their own desktop and on the agent's. A close can lose work that was not saved, and tidying up is what the line `close "App"` is for |
| The agent's own desktop | The owner's decision of 2026-12-18: the agent gets a place of its own to work, where it opens, uses, moves and closes its own windows while the person's pointer and keyboard focus stay where they are, and the person can watch. Built in v2, before the app window. Windows: background mode gains a second desktop object, which needs no install and no administrator step and is tied to no edition (run on Windows 11 Pro only); offhand never calls `SwitchDesktop`. A Remote Desktop child session would add real input, drag and a clipboard of its own, but needs Pro or better, an administrator step and an account password, so it is not the first route. That is what the outside projects Anode and BgDesk say of it; it was not run, and they are named for the idea only: no code of theirs is used. Linux X11: an X server without a screen that offhand finds installed, whose window manager offhand is itself, with a session bus of its own, and not a second pointer on the real display through XInput2, whose support in the toolkits is uneven (from documentation). macOS can post events to one process and act behind other windows, but has no second pointer or focus, so it can match background mode only (also from documentation) |
| Interface | CLI and MCP server, over standard input and output or, when asked, over HTTP on 127.0.0.1 with a token. No window in v1 |
| App window | Slint, the owner's pick of 2026-12-18, for the tray app, the settings window and first-run onboarding. They live in a crate of their own, built as a program of its own, which talks to offhand only through the TOML config file and the `offhand` CLI: the CLI and MCP binary gains no toolkit dependency, and replacing the toolkit means replacing that one crate. Slint was the only candidate that had a tray icon, full form controls, bidirectional text, screen-reader support and a near-native look with no web view. It is used under its royalty-free licence, which asks for a visible attribution; offhand's own code stays Apache-2.0. The guide-mode overlay and the small window that shows the agent's own desktop are not built with the toolkit: they are window attributes and 2D drawing in the platform crates. What would reverse the pick: if every dependency must be under a permissive open-source licence, the choice becomes egui, with Arabic text in the wrong order until egui gains bidirectional text |
| OS order | Windows, then Linux X11, then macOS |
| The Linux accessibility switch | The owner's decision of 2026-12-28: offhand never switches accessibility on for the session (`IsEnabled` of `org.a11y.Status`), which would write a desktop setting. On a desktop with no screen reader it is off, so `offhand doctor` says that as a note and counts no problem: some apps can be read with it off and some cannot (GTK 3 was read with it off, and no other toolkit was run that way), and the note names the command the person switches it on with |
| Linux stack | Raw `zbus` for AT-SPI over D-Bus; `x11rb` for X11 windows, XTEST input and capture; a poll of the keymap for the stop key; XInput 2.1 raw events, through `x11rb`, for the person's own input (offhand's own events are the ones from the XTEST device pair that it announced before posting; no grab, no hook, and no key, button or point is kept) |
| HTTP client | `ureq` for the v2 model loop: a blocking client, so no async runtime is added and the ban on tokio's `net` feature stays. It is in at 3.6.0, read from crates.io on 2026-12-22, with none of its default features: TLS is the system's own through `native-tls`, since the crates of rustls carry licenses the dependency policy does not list (ISC, BSD-3-Clause, CDLA-Permissive-2.0), and on Linux OpenSSL is built into the binary so that it needs no library installed |
| First proof of the model loop | The OpenAI-compatible client is built and tested against a scripted offline model first, and proven against a real endpoint after: a local model server or a hosted one, by base URL |

## Command grammar

One command per line. `T` is a target: `#12` is element 12 of the latest
snapshot, `"Save"` or `button "Save"` is the element of that name, looked up
when the line runs, and `640,400` is a point in screenshot pixels: a pixel of the picture
the MCP tool `observe` last returned for the session's window, counted from
its top left. A session that sent no such picture refuses a point.

| Command | Example | State |
| --- | --- | --- |
| `click` | `click #12`, `click "Save"`, `click button "Save"`, `click #12 double`, `click 640,400 right`, `click #3 ctrl` | built |
| `move` | `move #7` | built |
| `drag` | `drag #3 #9` | built |
| `scroll` | `scroll #20 down 5` | built |
| `type` | `type "hello\n"` | built |
| `set` | `set #31 "Sam"` | built |
| `key` | `key ctrl+shift+t`, `key tab*3` | built |
| `focus` | `focus #4` | built |
| `open` | `open "Notepad"`, `open "https://example.com"` | built |
| `close` | `close "Notepad"` | built |
| `upload` | `upload "C:\Users\Sam\report.pdf"` | built |
| `clipboard` | `clipboard set "Sam"`, `clipboard get`, `clipboard clear` | built |
| `wait` | `wait 500`, `wait "Ready"`, `wait "Loading" gone 5000` | built |
| `confirm` | `confirm "Send the email to Sam?"` | built |
| `toggle`, `check`, `uncheck`, `expand`, `collapse`, `select` | `expand #8` | built |
| `window` | `window front`, `window move 100,80`, `window resize 900x600`, `window minimize`, `window maximize`, `window restore` | built |
| `hold`, `release` | `hold shift`, `hold mouse #3`, `release mouse` | built |
| `look`, `done` | `look screenshot`, `done "Saved"` | `done` in `offhand run` only; `look` is [#191](https://github.com/YrFnS/offhand/issues/191) |
| `circle`, `box`, `arrow`, `highlight`, `note`, `say`, `clear` | `circle #42 "Dark mode" red`, `box 100,200 400,350`, `say "Saving the file"` | built, in every mode but a dry run; `say` writes on the screen, and a spoken one is [#235](https://github.com/YrFnS/offhand/issues/235) |

## What works

**Win / Linux / macOS** hold one of the three states from
[`AGENTS.md`](AGENTS.md#platforms): `works` (somebody ran it there), `compiles`
(CI built it) or `none`. A dash marks a row that does not apply.

**From** names the projects a feature was learned from: A = agent-desktop,
B = agent-browser, D = DeskDive, F = Freefall, G = Glide, M = mcp-windows,
P = PandaDive, U = browser-use, W = Windows-MCP. A dash means none of them.

### Perception

| Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- |
| A window as a numbered list of elements: role, name, value, state, place and what each can do | A G F | works | works | none |
| The whole of a long list, a tree or a long text, by scrolling or by the row's name | A | works | compiles | none |
| The open menus, dialogs and popovers of the window by name, and a list of only those | A | compiles | compiles | compiles |
| A table by its rows: its header, then a line for each row, with a number for each cell | A | compiles | compiles | none |
| Numbers hold for one snapshot: an older one is refused with `stale_ref` | A G | works | works | compiles |
| Filters: interactive elements only, what is under one element, a chosen app or window | A | works | works | compiles |
| One short line for each element, and JSON on request | – | works | works | compiles |
| A limit on the size of a snapshot, as a setting | F G | works | works | compiles |
| Only the elements that match a text or a role | – | works | works | compiles |
| Headings of a web page have a role of their own, to find or list them by | – | compiles | compiles | none |
| Web pages through the same list: Edge, Chrome and Firefox | – | works | none | none |
| Password values are never read, and payment card details are never listed | G F | works | works | none |
| A picture of a display or a window as PNG | D G A | works | works | compiles |
| A picture by itself when a window has few usable elements | G | works | works | compiles |
| The numbers of the elements drawn on the picture of the window, in a frame each | B M W | compiles | compiles | compiles |
| Pixels of a picture mapped to points on the screen | G F | works | compiles | compiles |
| Lists of the running apps, windows and displays | A | works | works | none |
| After a batch, what is new, changed and gone since the snapshot before, by the identity the system gives an element | – | compiles | compiles | compiles |
| After a batch, a wait until the window stops changing | G | works | works | compiles |

### Actions

| Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- |
| The commands of the grammar table | G F | works | works | compiles |
| Several lines in one call: the first that fails drops the rest | A G | works | works | compiles |
| Older Windows controls tell their app what was chosen, as after a click | A | works | none | none |
| `set` gives a date picker of Windows Forms a date, a time or both, and its app hears of it | – | works | none | none |
| `set` puts a number into a slider that takes nothing else, as those of WPF, inside its range | – | compiles | none | none |
| A line names its element: `click "Save"` | A | works | compiles | compiles |
| An element is checked again right before the action, and refused if it changed or is disabled | G F | works | works | compiles |
| Typing in any keyboard layout, at a set pace | G F D | works | works | none |
| A key line presses punctuation keys, by the keyboard layout of the window in front | – | compiles | none | none |
| `set` checks that the keyboard is in the field, where only the keyboard can write it | G | none | compiles | none |
| `open` for apps, folders and web addresses | G F | works | works | none |
| `close` for an app: unasked for one the session opened itself, never by force | A G | compiles | compiles | none |
| `upload` hands a file to a web page or an app, in the file dialog it opened: the common one of Windows, and that of GTK 3 on the agent's own desktop of Linux; the person is asked about every file | B U | compiles | works | none |
| Guide mode: every line that acts is refused, and shapes with a text point at elements for the person | D F G | works | works | none |
| What an agent draws while it works: a shape at an element, at a pixel or over an area, and a text at no place (`say`), each text after the mark `offhand: `; in the modes that act it goes by itself, and none of it shows while the session asks its question | D F G | compiles | compiles | none |
| A frame around the next element and a bar that says what the session does, both off by default, click-through and in no picture of offhand's | A D F G | works | works | none |
| Notifications of the apps on the agent's own desktop, read, pressed and dismissed as a window `Notifications` | A | none | works | none |
| `toggle`, `check`, `uncheck`, `expand`, `collapse` and `select` | A | works | works | none |
| The clipboard, read, written and cleared for one batch, then given back to the person | A | compiles | compiles | none |
| A key or a mouse button held down over other lines, and let go however the batch ends | A F | compiles | compiles | none |
| `set` puts a date or a time into a field of a web page, on the agent's own desktop | – | works | none | none |
| `window` lines: front, move, resize, minimize, maximize, restore | A | works | compiles | none |
| `open` also takes the file name of a listed app's program | A G | works | none | none |
| A pointer that travels at a set speed instead of jumping | G D | compiles | works | compiles |

### Modes and desktops

| Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- |
| dry-run: prints the actions and does nothing; the default | F G | works | works | compiles |
| drive: the real mouse and keyboard, chosen for each session | F A D | works | works | none |
| background: one app through accessibility, with the person's pointer and keyboard left alone | F A | works | works | none |
| background refuses what it cannot do with `needs_drive` | F | works | works | compiles |
| auto: background where it can, drive where it must | – | compiles | works | compiles |
| Lines act in the session's current window only | F | works | works | compiles |
| A desktop of the agent's own, which the person can watch | – | works | compiles | – |
| One server for both desktops | – | works | – | – |
| The menus and dialogs of the session's window are read with it | A F G | works | works | none |
| A session with a name, which a later server goes on with | A | compiles | compiles | none |
| Several windows in one session | A | works | compiles | none |

### Safety and control

| Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- |
| Every line passes the safety gate, in every mode and from every entry point | G F D | works | works | compiles |
| Risk words and shortcuts, in English and Arabic | G F | works | works | compiles |
| Typing into password and card fields, and unusual addresses, need a person's yes | G | works | works | compiles |
| `offhand allow`: a person's yes to the Send of one window for a time, given before they leave | – | works | none | none |
| What the person copied is read only after their yes, and never when its app marked it as a secret | – | compiles | compiles | none |
| A question on the machine that an MCP caller cannot answer; no answer means no | D F G | compiles | works | none |
| Points only inside the session's window | D F | works | works | compiles |
| Esc twice stops the session and lets go of held keys and buttons | F D G | works | works | none |
| The person's own input pauses real input until `unpause` | D F G | works | works | none |
| offhand's own input is told apart from the person's | F | works | compiles | none |
| Apps the agent is not shown, or the one app that it is (`[apps]`) | F | compiles | compiles | none |
| Agents on one computer see each other, and a window belongs to one of them | – | works | compiles | none |
| Limits on the lines of a batch and of a session | G | works | works | compiles |
| Tools say that text on the screen is data and no instruction | G | works | works | compiles |
| No telemetry | F | works | compiles | compiles |

### Interfaces

| Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- |
| `offhand observe` | A D | works | works | none |
| `offhand act` | A F | works | works | compiles |
| `offhand screenshot` | A D | works | works | compiles |
| `offhand apps`, `offhand windows`, `offhand displays` | A | works | works | compiles |
| `offhand mcp` | D F A | works | works | compiles |
| `offhand mcp --print-config` for Claude Code, Codex, Cursor and OpenCode | D F | works | works | compiles |
| `offhand setup`: the first start says what works, and connects an agent after a yes | F D A | compiles | works | compiles |
| `offhand mcp --http`: the same server over HTTP on this computer, with a token | F | compiles | works | compiles |
| `crates/c`: a C library that reads a window and runs lines, with the rules of a server | A | compiles | works | compiles |
| `offhand mcp --read-only` | A | works | compiles | compiles |
| `offhand run --json-lines`: a line of JSON for each step | – | compiles | compiles | compiles |
| `--json` with stable error codes | A | works | works | compiles |
| `--stdin` for text that must not be in the arguments | A | works | works | compiles |
| `offhand skill`: the guide for coding agents | A D | works | works | compiles |
| `offhand-panel`: the list of agents with a Stop for each | A | works | compiles | none |
| `offhand-panel`: a task typed into the window, started in a chosen mode and stopped there | G F P | compiles | compiles | none |
| `offhand-panel`: an icon in the notification area that the program stays behind, with Show the window, Stop all and Quit | G F P | compiles | none | none |

### The loop

| Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- |
| `offhand run "task"` | G F D | works | works | compiles |
| A model endpoint that speaks the OpenAI API | G F D | compiles | compiles | compiles |
| Anthropic's API with the person's own key | G F | compiles | compiles | compiles |
| A model named `vendor:model`, with its key in a private file (no file on Windows) | F D | compiles | compiles | compiles |
| A picture goes to an endpoint's model with a window that has little to read, off by default | G | compiles | compiles | compiles |
| An endpoint's model is asked to think as little as it accepts | G D | compiles | compiles | compiles |
| `offhand key`: the key of an endpoint in the system's key store, for its host alone | G F | compiles | compiles | none |
| `offhand models`: the models of an endpoint, and the time to its first word | G F | compiles | compiles | compiles |
| A line typed during a run is its new task, from the next step on | G | compiles | compiles | none |
| The lines of a reply run while the model still writes it, off by default | G F | compiles | compiles | compiles |
| A task that is one plain command, as `scroll down` or `open Notepad`, needs no model | G F | compiles | compiles | compiles |
| A reply with no valid command is asked again | G | works | compiles | compiles |
| A model whose service fails for a moment is asked again | G | compiles | compiles | compiles |
| `done` is checked against a fresh reading | G | works | works | compiles |
| Limits on steps and on turns without progress | G | works | compiles | compiles |
| Limits on the time of a run and on the questions it puts to the person | – | compiles | compiles | compiles |
| The person's own instructions and notes for each app | G F | compiles | compiles | none |
| Claude Code or Codex as the model | G F P | works | works | none |
| OpenCode as the model, in one session over the [Agent Client Protocol](docs/acp-harnesses.md) | P | compiles | compiles | none |
| One session of Claude Code for a whole run, off by default | G F P | compiles | compiles | none |
| A list of the tasks that ended, off by default, with `offhand history` to read and delete it | F | compiles | compiles | compiles |
| A script of replies in place of a model, for demos and tests | F | works | compiles | compiles |

### Settings and checks

| Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- |
| One TOML file, with a default for every setting | D F | works | works | compiles |
| Settings for modes, keys, limits, questions, pictures and risk rules | G F D | works | works | compiles |
| `offhand doctor` | F D A | works | works | compiles |
| `offhand bench` | D F G | works | works | compiles |
| `offhand bench --line`: the time of one action in background mode | D F G | compiles | compiles | compiles |
| `benchmarks/`: the same tasks through offhand and other tools | – | works | none | none |
| A timing log of each step, off by default, and `offhand replay` | F A | works | compiles | none |
| The tokens each step of `offhand run` cost, in the timing log, and their sum at the end of the run, where an endpoint's reply names them | D F | compiles | compiles | compiles |

### Platforms and build

| Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- |
| Windows 10 and later, x64 | A F D | works | – | – |
| Linux X11, x86_64 | A F D | – | works | – |
| ARM64 archives for Windows and Linux in a release | A D | none | none | – |
| macOS 13 and later | A G F | – | – | none |
| Tests of the source rules | A | works | works | compiles |
| CI on Windows, Linux and macOS | A | works | works | works |
| Install with `cargo install` | D | works | works | compiles |

## Not planned

Mascot, hosted-service client, bundled model, auto-updater, sandboxes.
