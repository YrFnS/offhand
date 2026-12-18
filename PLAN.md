# Plan

Status: pre-alpha. On Windows, `offhand doctor` says whether offhand can work on the computer, `offhand windows` and `offhand observe` read the screen, and `offhand mcp` gives a harness `observe` and `act` on one window. A line the safety gate stops opens a question on the machine. `offhand screenshot` saves a picture of one window or one display. In background mode a line acts on a window behind the one in front and leaves that one in front. Drive mode posts real mouse and keyboard input, only while the session's window is in front; a whole drive line has not been seen to run through `offhand mcp` yet. Pressing Esc twice stops a session for good; the watch has seen key presses posted through Windows, not yet a key on a keyboard. `offhand act` on the command line is dry-run only.

This file lists every feature offhand plans to build, in build order. Tiers run
top to bottom; inside a tier, areas run top to bottom. A feature outside this
file is added here first ([`AGENTS.md`](AGENTS.md#scope)).

**From** names the projects the feature was learned from: A = agent-desktop,
D = DeskDive, F = Freefall, G = Glide, P = PandaDive. A dash means none of them.

**Win / Linux / macOS** hold one of the three states from
[`AGENTS.md`](AGENTS.md#platforms): `works`, `compiles`, `none`. A dash marks
a row that does not apply to that OS. v2 and v3 tables gain these columns when
work on the tier starts.

## Decisions

| Topic | Choice |
| --- | --- |
| Language | Rust, one self-contained binary per OS |
| License | Apache-2.0 |
| Layout | Cargo workspace: `core`, one platform crate per OS, and the `offhand` binary |
| Brain | None shipped. v1: the user's harness drives offhand over MCP. v2: the user's own key, or their CLI harness |
| Perception | Accessibility tree first (UI Automation, AT-SPI, AX), screenshot as fallback |
| Action format | One command per line, run in order |
| Modes | dry-run (default), background, drive; guide in v2 |
| Interface | CLI and MCP stdio server. No window in v1 |
| OS order | Windows, then Linux X11, then macOS |

## Command grammar

One command per line. `T` is a target: `#12` is element 12 of the latest
snapshot, `640,400` is a point in screenshot pixels.

| Command | Example | Tier |
| --- | --- | --- |
| `click` | `click #12`, `click #12 double`, `click 640,400 right`, `click #3 ctrl` | v1 |
| `move` | `move #7` | v1 |
| `drag` | `drag #3 #9` | v1 |
| `scroll` | `scroll #20 down 5` | v1 |
| `type` | `type "hello\n"` | v1 |
| `set` | `set #31 "Sam"` | v1 |
| `key` | `key ctrl+shift+t`, `key tab*3` | v1 |
| `focus` | `focus #4` | v1 |
| `open` | `open "Notepad"`, `open "https://example.com"` | v1 |
| `wait` | `wait 500` | v1 |
| `confirm` | `confirm "Send the email to Sam?"` | v1 |
| `toggle`, `check`, `uncheck`, `expand`, `collapse`, `select` | `expand #8` | v2 |
| `hold`, `release` | `hold shift`, `release mouse` | v2 |
| `look`, `say`, `done` | `look screenshot`, `done "Saved"` | v2 |
| `circle`, `arrow`, `box`, `highlight`, `note`, `draw`, `clear` | `circle #42 "Dark mode" red` | v2 |

## v1: core loop, driven by the user's harness over MCP

### Perception

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | Snapshot of one app or window as a numbered element list: role, name, value, state, bounds, available actions. Windows: `offhand observe` prints it | A G F | works | none | none |
| [ ] | Snapshot-scoped refs: a ref from an older snapshot is refused with `stale_ref`. `offhand mcp` refuses them | A G | works | compiles | compiles |
| [ ] | Snapshot filters: interactive elements only, subtree of one element, chosen app or window. Windows: `offhand observe` takes them | A | works | compiles | compiles |
| [ ] | Snapshot text is one short line per element; JSON only on request. Windows: `offhand observe` | – | works | compiles | compiles |
| [ ] | Snapshot size cap, a setting; a cut snapshot says where it was cut. Windows: `offhand observe` | – | works | compiles | compiles |
| [ ] | Snapshot of only the elements matching a text or role, so finding one control needs no full snapshot. Windows: `offhand observe --text` and `--role` | – | works | compiles | compiles |
| [ ] | Web pages through the same tree: the active tab of Chrome, Edge and Firefox, in the user's own profile | – | none | none | none |
| [ ] | Password field values are never read. Core drops them; Windows does not ask for the value of a field it marks as a password. No run against a real password field yet | G F | compiles | none | none |
| [ ] | Screenshot of a display or window as PNG, with a maximum size and display choice. Windows: `offhand screenshot` takes a window as itself, also when it is covered or off screen, or one display; the longest side is the setting `screenshot.side_pixels`. One display at 100% is all that has run | D G A | works | compiles | compiles |
| [ ] | Automatic screenshot when the tree exposes too few elements | G | none | none | none |
| [ ] | Screenshot pixels mapped to screen points, DPI and multi-display aware. Core maps a pixel to the screen point in its middle, and `offhand screenshot` prints the captured rectangle and the scale. Not run on a scaled display or with more than one | G F | compiles | compiles | compiles |
| [ ] | List running apps, windows and displays. Windows: `offhand windows` lists windows; apps and displays are not built | A | compiles | none | none |
| [ ] | After a batch, wait for the screen to change with bounded retries before reporting | G | none | none | none |

### Actions

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [x] | Parser for the v1 commands in the grammar table | G F | works | compiles | compiles |
| [ ] | Batch: several lines in one call; a failure or refusal drops the rest. `offhand mcp` runs them | A G | works | compiles | compiles |
| [ ] | An element is re-checked just before acting and refused if it changed or is disabled. In core, and Windows answers the read; `offhand mcp` reaches it | G F | compiles | compiles | compiles |
| [ ] | Typing is layout-independent (Unicode input), with pacing. Windows types each character as a Unicode key event and waits `drive.type_pause_millis` after it; text with accented, Arabic and non-BMP characters was read back as typed from a Character Map field, through the platform and not yet through a drive line | G F D | compiles | none | none |
| [ ] | `set` verifies focus landed in the field before replacing its contents | G | none | none | none |
| [ ] | `open` resolves app names, folders and web URLs; an ambiguous name opens nothing | G F | none | none | none |

### Modes

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [x] | dry-run: prints the planned actions, posts nothing; the default | F G | works | compiles | compiles |
| [ ] | drive: real mouse and keyboard input, opt-in per session. Core lays out the events and releases what it holds, and refuses a line when the session's window is gone, is not in front, or does not hold a point the line moves the pointer to. It reads the window before every event, so a line ends where its window leaves the front. A `scroll` that names no element is refused. Windows posts the events with `SendInput`: pointer, click, wheel, keys and typing were seen on a Character Map through the platform. Through `offhand mcp --mode drive` only refusals have been seen, with the window not in front | F A D | compiles | none | none |
| [ ] | background: accessibility actions on one bound app; pointer, focus and clipboard untouched. Windows performs press, set and scroll behind the window in front and leaves it in front; taking focus, and a press on an element that can also be selected, need the window in front (see open questions). Through `offhand mcp --mode background` a press changed a Character Map behind another window | F A | works | none | none |
| [ ] | background refuses what it cannot do with `needs_drive`. In core; `offhand mcp` reaches it | F | compiles | compiles | compiles |
| [ ] | A session binds to one target app; actions outside its windows are refused. An `offhand mcp` server binds to the first window it reads, by handle, and refuses any other. On Windows a handle names the window of the process that had it when it was listed: once that window is gone the handle is refused as `stale_ref` | F | compiles | compiles | compiles |

### Safety and control

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | Safety gate in front of the executor for every mode and entry point. Every mode passes it; `offhand mcp` is the first entry point. Windows: a click on a title bar's Close button was stopped through the server | G F D | works | compiles | compiles |
| [ ] | Risk rules: buttons and shortcuts that send, post, submit, pay, delete, quit or close. Shortcuts work; labels are judged on the element as it is read again when the line runs | G F | compiles | compiles | compiles |
| [ ] | Typing into a password field, and opening files or addresses outside the allowed schemes, need confirmation. `open` works; a password field is judged as it is read again when the line runs. No real password field has been tried | G | compiles | compiles | compiles |
| [ ] | Local confirmation dialog that an MCP caller cannot answer; no answer means no. Windows: a system message box, default No, closes itself at `safety.confirm_millis`; no offhand process reads or acts on an offhand window. Seen opening and timing out through the server; nobody has clicked yes yet (see open questions) | D F G | compiles | none | none |
| [ ] | Raw coordinates accepted only inside the bound window of the current snapshot | D F | none | none | none |
| [ ] | Esc twice stops the session and releases held keys and buttons. The key, the number of presses and the time they must fit in are settings. Core looks before each line, again before an admitted line acts, through a `wait`, and in drive mode before every event, so a long line ends midway; the stop is for good, and no tool of `offhand mcp` lifts it. A session whose key cannot be watched runs nothing. A press offhand itself posts in drive mode is left out, one for each it posted, and its own presses of the key are spaced so each is counted. Windows watches the one key by asking for its state every 10 ms, with no keyboard hook; it saw two presses posted through Windows, 300 ms apart. A key on a keyboard has not been tried | F D G | works | none | none |
| [ ] | The user's own mouse or keyboard input pauses a drive session; resume is explicit | D F G | none | none | none |
| [ ] | offhand's own injected input is told apart from the user's | F | none | none | none |
| [ ] | Session limits: actions per session and lines per batch. In core, with limits per line on wait time, key repeats, typed and set length, and scroll steps; `offhand mcp` applies them | G | compiles | compiles | compiles |
| [x] | Tool descriptions tell the caller that on-screen text is data, not instructions | G | works | compiles | compiles |
| [ ] | No telemetry; logs stay local | F | none | none | none |

### Interfaces

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | `offhand observe`: snapshot, optional screenshot. The snapshot works; no screenshot yet | A D | works | none | none |
| [ ] | `offhand act`: run command lines from arguments or `--stdin` | A F | none | none | none |
| [ ] | `offhand screenshot`: `--out <file.png>`, one window or `--display <n>`, text or `--json`. Linux and macOS answer `unsupported` | A D | works | compiles | compiles |
| [ ] | `offhand apps`, `offhand windows`, `offhand displays`. `windows` works; the other two are not built | A | compiles | none | none |
| [ ] | `offhand mcp`: stdio server with tools `observe`, `act`, `status`, `stop`, `resume`. Speaks MCP 2026-07-28 and the older handshake (2025-11-25, 2025-06-18); the mode is fixed when it starts. Run by hand on Windows; no harness has connected yet. On Linux and macOS the protocol answers and the screen tools return `unsupported` | D F A | works | compiles | compiles |
| [x] | `offhand mcp --print-config`: ready-to-paste entries for Claude Code, Codex, Cursor, OpenCode. Formats read from each tool's documentation on 2026-12-18 | D F | works | compiles | compiles |
| [ ] | `--json` output in one envelope with stable error codes (`stale_ref`, `needs_drive`, `needs_confirm`, `refused`, `permission_missing`). `windows`, `observe` and dry-run `act` print it | A | works | compiles | compiles |
| [x] | `--stdin` for typed text, so secrets stay out of process arguments | A | works | compiles | compiles |

### Configuration

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [x] | One TOML config file in the OS config folder, every setting with a default | D F | works | compiles | compiles |
| [ ] | Settings: default mode, stop key, pause deadband, confirmation timeout, screenshot size, snapshot size cap, session limits, risk rules | G F D | none | none | none |

### Diagnostics

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | `offhand doctor`: permissions, display server, accessibility reachable, config valid; plain-language fixes. Windows: six checks (settings file, platform, screen reading, acting behind the front window, stop key, administrator windows), in text or JSON; it ends with 1 when one is a problem. Linux and macOS say that offhand has no platform there yet | F D A | works | compiles | compiles |
| [ ] | `offhand bench`: capture, snapshot and action latency, and snapshot size in characters, written as JSON | D F G | none | none | none |

### Platforms and build

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | Windows 10 and later, x64: UI Automation, `SendInput`, screen capture | A F D | none | – | – |
| [ ] | Linux X11, x86_64: AT-SPI over D-Bus, XTest, X11 capture | A F D | – | none | – |
| [ ] | macOS 13 and later: AX, CGEvent, ScreenCaptureKit; permission guidance | A G F | – | – | none |
| [x] | Source-rule test: 400-line cap, crate dependency direction, no OS code in core | A | works | compiles | compiles |
| [x] | CI: fmt, clippy and tests on Windows, Linux and macOS runners | A | works | works | works |
| [ ] | Install from source with `cargo install`. Windows: `cargo install --path crates/offhand --locked` into a scratch folder gave a binary that ran `doctor` | D | works | compiles | compiles |

## Before the first release

- [ ] `SECURITY.md` and GitHub private vulnerability reporting
- [ ] `NOTICE`, as soon as the first borrowed code lands
- [ ] Release binaries per target with `SHA256SUMS`
- [ ] `CONTRIBUTING.md`, when the first outside pull request arrives

## v2: our own loop, a face and a voice

### Brain

| Feature | From |
| --- | --- |
| `offhand run "task"`: our own observe, plan, act loop | G F D |
| Own key over OpenAI-compatible HTTP: OpenAI, OpenRouter, DeepSeek, Groq, Gemini, Ollama, LM Studio, vLLM, any base URL | G F D |
| Anthropic API | G F |
| `vendor:model` provider strings; keys read from the environment or a user-only key file | F D |
| Commands run line by line while the reply is still streaming | G F |
| Thinking off, or the lowest reasoning effort the model accepts, remembered per model | G D |
| Retry on transient errors, only before any text has arrived | G |
| Text-only models work from the tree alone; image input is automatic, on or off | G |
| A reply with no valid command is asked again | G |
| `done` is verified against a fresh look before the task ends | G |
| Maximum steps per task; three turns without progress stop it | G |
| Steer: a new instruction mid-task replaces the course | G |
| Custom instructions and per-app notes | G F |
| List a provider's models; test connection with time to first token | G F |
| Instant commands with no model call: scroll, next tab, zoom, press keys, open app, "again" | G F |
| The user's CLI harness as the brain, as a long-lived session: Claude Code, Codex, Gemini CLI, OpenCode, Antigravity, Kilo, Kimi | G F P |
| ACP client, one protocol for every harness that speaks it | P |

### Actions and windows

| Feature | From |
| --- | --- |
| Element actions: toggle, check, uncheck, expand, collapse, select | A |
| `hold` and `release` for keys and mouse buttons, always released on stop | F A |
| Window control: focus, move, resize, minimize, maximize, restore | A |
| Launch and close apps | A G |
| Clipboard get, set and clear | A |
| Eased pointer travel with a speed setting | G D |

### Guide mode and overlay

| Feature | From |
| --- | --- |
| guide mode: answers, points and draws; refuses every acting command | F G |
| Drawings: circle, arrow, box, highlight, note, freehand line, clear; optional color | G F D |
| Click-through overlay, excluded from offhand's own screenshots | D |
| Cursor badge that shows where the next action will land | F G A |
| Status pill: idle, listening, thinking, working, paused, error, done; Stop and Confirm buttons | D F |
| MCP tool `annotate` | D |

### Voice

| Feature | From |
| --- | --- |
| Push to talk with a global shortcut; the microphone is open only while held | F |
| Local speech-to-text through a Whisper server on the loopback address | F D |
| Hosted speech-to-text through the user's provider key | F |
| Speech language setting | F G |
| Partial speech is acted on once the request is complete | F G |
| Voice from a WAV file, for tests | F |
| Audio stays in memory and is never written to disk | G |

### Interfaces and diagnostics

| Feature | From |
| --- | --- |
| Agent skill file shipped in the binary: `offhand skill` | A D |
| MCP `--read-only`: only tools that change nothing | A |
| Named sessions | A |
| After a batch, report the elements that changed instead of a full snapshot. Needs element identity that outlives one snapshot | – |
| Per-step timing log (observe, transport, inference, dispatch, app response) as local JSONL, and `offhand replay` | F A |
| `offhand run --dry-run` against a scripted offline model, for demos and tests | F |

## v3: on demand

### Brain and perception

| Feature | From |
| --- | --- |
| Live realtime mode: one model hears, sees and acts; talking over it stops voice and actions | F D |
| Fast decision model for bounded questions: for me, done, risky, stale | F |
| Local grounding model for click targets, as an optional local server | D P F |
| Continuous screen stream that sends only changed frames | F |
| Tools before clicks: files, clipboard, calendar and other direct tools ahead of mouse and keyboard | P |
| Notifications: list, dismiss, act | A |
| Menus, sheets, alerts and popovers listed as surfaces | A |

### Privacy and safety

| Feature | From |
| --- | --- |
| Private mode: capture and read one app, mask everything else | F |
| Exclude named apps from capture | F |
| Consent screen naming every hosted service before the first frame is sent | F |
| Keys in the OS keychain | G F |
| Provider errors that echo a key are scrubbed before display or logging | F |

### Platforms and distribution

| Feature | From |
| --- | --- |
| Wayland: capture and input through the desktop portals | F D A |
| Windows ARM64 and Linux ARM64 builds | A D |
| Installers: MSI, AppImage, signed and notarized DMG | F P |
| Package managers: winget, Homebrew, npm wrapper | A |
| One-line install scripts that verify checksums | D F |
| MCP over local HTTP with a bearer token | F |
| C library for embedding | A |

### App

| Feature | From |
| --- | --- |
| Tray or menu-bar app: ask field, mode switch, running task, Stop | G F P |
| Settings window and first-run onboarding with a no-key dry run | G F |
| Task history | F |
| Spoken replies with on-device speech | G F |

## Not planned

Mascot, hosted-service client, bundled model, auto-updater, sandboxes.

## Open questions

- macOS stays at `compiles` until someone with a Mac runs it.
- Do each vendor's terms allow a third-party app to spawn their CLI on a
  subscription? Answer before building the spawned-harness path.
- Which harnesses speak ACP today?
- The v1 confirmation dialog on Linux needs a native window with no extra
  dependency.
- Risk words ship in English only, and a label written in look-alike letters
  (full-width, Cyrillic) is not matched. Decide before a snapshot feeds the
  gate: ship word lists per language, and normalize labels (NFKC needs a
  Unicode table, so a dependency or a vendored one).
- The gate judges one element per command. `drag` onto a risky target and
  `set` or `focus` on a risky control pass unchecked. `offhand mcp` now
  calls the executor, so on Windows `set` and `focus` are reachable this way.
- The size of standard input that `act --stdin` reads has no limit yet.
- Dry-run judges `type` and `key` on the element that has focus now. After a
  `focus` line in the same dry run that is not the element a real run would
  type into, so a dry run can allow what the real run stops for confirmation.
- Windows, background mode: a window came to the front on an accessibility
  action because of UI Automation's own `AutoSetFocus` setting, which offhand
  now turns off. Measured with the window behind another one, five runs per
  cell (`crates/windows/tests/foreground`): press, toggle, select, set value
  and scroll left the front window alone and took effect on Win32, Windows
  Forms, WPF and Chromium. Still open:
  - Taking focus brings the window forward with either setting, so `focus`
    is refused behind the front window. `type` and `key` need focus, so they
    stay drive-only.
  - A press through Invoke on an item of an open Win32 list still brought
    the window forward (5 of 5), so a press on an element that offers both
    Invoke and SelectionItem is refused behind the front window. That rule
    is wider than the one case seen; measure tabs, tree items and list items
    in the other frameworks. Windows may perform that press as a synthesized
    click, which would move the pointer even in front: not checked.
  - Not measured: WinUI 3, modern .NET, minimised or elevated windows, other
    virtual desktops. Only Character Map has been acted on through
    `Platform::act`; the other frameworks through raw pattern calls.
  - In front, UI Automation no longer focuses an element before acting on
    it. The in-front tests pass; an app that needs focus first has not been
    met.
  - Select on a Windows Forms radio button returned success and changed
    nothing (0 of 5). A press that reports success without effect needs the
    "wait for the screen to change" row.
  - Whether the window is in front is read once, then the action runs.
- Windows: the desktop tests are run by hand; CI does not run them, so CI
  cannot tell if the `AutoSetFocus` setting stayed on. With nobody at the
  desk Windows sometimes will not bring a new window to the front, and the
  halves that need that are skipped: one (setting a value in front) has not
  run on current code. Run
  `cargo test -p offhand-windows --test read --test act -- --ignored --nocapture`
  with a person at the desk and expect every line to say `RAN`.
- Chromium (Edge 159): a page's elements were missing from the first read
  and present in the second, about 150 ms later. `observe` does not read
  twice yet.
- The Chromium measurement starts Edge on a new profile. Without three
  extra flags Edge signs that profile in to the Windows user's Microsoft
  account and syncs their extensions into it; the flags were seen to work
  once, on Edge 159. Check before running that test on a newer Edge.
- Windows: a window handle can be given to a new window after the old one
  closes. A handle is now refused unless its window belongs to the process,
  told by id and start time, that had it when it was listed. Still open:
  - A process that closes a window and gives a new one of its own the same
    handle is not told apart.
  - The owner is checked, then the window is read: two steps, with a moment
    between them. `offhand mcp` has the same moment between its check of the
    bound window and the listing that follows.
  - A window whose process cannot be opened is refused with `io`, so a
    window of a program run as administrator cannot be read at all.
  - Real handle reuse has not been observed; a test seam and a closed window
    stand in for it.
- The stop key, on Windows:
  - The watch has seen two presses of Esc that another program posted
    through Windows, 300 ms apart, and no key on a keyboard yet. With a
    person at the desk, run
    `OFFHAND_PERSON_SECONDS=30 cargo test -p offhand-windows --test stop_key -- --ignored --nocapture`,
    press Esc twice, and expect `RAN`. Then hold Esc between the two
    presses: it should still count two.
  - Windows reports the key as not down while the window in front belongs
    to a program run as administrator, on the secure desktop and on a locked
    screen (from its documentation, not measured). A stop pressed there is
    not seen, and offhand cannot tell that it is blind.
  - A tap shorter than the 10 ms between two looks is caught only by a bit
    that another program asking about the same key can take first.
  - A drive line now ends at the next event after a stop, and the caller is
    told as for a stop before the line: it cannot tell that part of the
    line was posted. One accessibility action, and one pace or typing
    pause, are not cut short.
  - The watch cannot tell a key offhand posts from one the person presses.
    Core leaves out one reported press for each press of the stop key it
    posted itself, inside the moments it was posting (to
    `safety.stop_settle_millis` after the last), and waits
    `safety.stop_pace_millis` after each such event so the watch counts
    every one. Still open: both defaults (100 and 30) are guesses from the
    10 ms watch and have not been measured on a desktop; `key esc*50` has
    not been run there; a person's press goes unseen in place of an own
    press the watch missed; a `type` whose line break is the stop key
    (`stop_key = "enter"`) is not covered; the pace has no upper bound and
    is outside `limits.wait_millis`.
  - More than 256 presses of the stop key between two calls break the watch
    for good, and the session then runs nothing until it is restarted. With
    Esc as the key, a long idle session beside an editor can reach that.
  - If the watch cannot start at the first `observe` and starts at a later
    call, presses made in between are not seen.
  - The tool `status` now asks the platform for presses, so it is no longer
    free of OS calls. It still reads no screen.
- Windows: a part inside a password field that the OS does not itself mark as
  a password has its value requested and then dropped before anything leaves
  the crate. To never request it, read values one element at a time in a
  window that has a password field.
- Windows: a window title is cut at 511 characters before `--title` matches
  it.
- Drive mode reads the session's window before every event it posts and
  ends a line when the window is gone, not in front, or does not hold a
  point the line moves the pointer to. Through `offhand mcp --mode drive`
  on Windows, with the window not in front, every line was refused. Still
  open:
  - No drive line has been seen to run to its end through `offhand mcp`:
    Windows would not bring the test's window forward while another was in
    use. Run one with a person at the desk.
  - One listing of the windows per event: its cost on a long `type` is not
    measured.
  - `scroll` with no element is refused in drive mode. Background mode
    answers `needs_drive` for it, so the advice leads to a refusal, and the
    refusal offers "a point", which is not built.
  - A point inside the window's rectangle can be covered by another window
    that stays on top.
  - The window can leave the front between the read and the event. The
    releases a cut line owes go to whichever window is in front by then.
  - Windows, one display at 100%: 24 of 27 elements of a Character Map had
    their middle inside the window's rectangle, and a click posted there
    landed on the element. Two hidden elements and a combo box's inner text
    report bounds that are not screen points; the last falls inside the
    rectangle only by where the window sits. Scaled displays and more than
    one display are not checked.
- Windows, posted input:
  - `SendInput` does not say when Windows blocks input bound for a window
    of a program run as administrator, so such a line can look done.
  - `key` with a character that is not a letter or a digit (`ctrl+/`) is
    refused; a plain `key a` types what the active layout has on that key.
    `type` refuses control characters other than tab and line breaks:
    decide whether the grammar should, for every OS.
  - A line break in `type` presses Enter, which presses a dialog's default
    button. The gate judges the focused element, not that button; the same
    holds for `key enter`.
  - Not measured: a pointer move to the first pixel of the desktop, swapped
    mouse buttons, the right and middle buttons, the horizontal wheel,
    drag, key combinations with Ctrl, Alt or the logo key.
  - A wheel line can succeed with no effect: Character Map's grid ignored
    the wheel while its font list took it.
  - `cargo test -p offhand-windows -- --ignored` now also runs tests that
    post real input. They post only while the Character Map they start is
    in front, and Windows often does not bring it there.
- Screenshots, on Windows:
  - `PW_RENDERFULLCONTENT`, the flag that captures a covered window as
    itself, is not on Microsoft's page for `PrintWindow`; the behaviour
    rests on the desktop test.
  - A window's picture is its whole rectangle, with the invisible resize
    border as a rim of a few junk pixels. Cropping to the visible frame
    would move the mapping's origin.
  - With no window and no display named, the window with the keyboard is
    taken, as `observe` does. `--out` overwrites a file without asking.
  - A capture of a window whose app never answers ends at the request
    timeout and leaves a thread behind. Protected video inside a normal
    window comes out black with no warning.
  - `Platform::capture` has a default body that answers `unsupported`,
    because five test doubles implement the trait and one sits at the
    400-line cap. Make it required when they are next touched.
  - Not run: more than one display, a scaled display, a window that keeps
    its content out of captures, browser and GPU-drawn windows.
  - `limits.request_millis` of 20 or less makes UI Automation refuse to
    start, and validation accepts 1.
  - For the rows that follow: an image for MCP meets the 1 MiB message
    cap as base64, and a capture is not bound to the session's window yet.
- `offhand doctor`: with `--json`, a run that finds a problem prints
  `"ok": true` and ends with 1; the verdict is in `data.problems`. Decide
  whether `ok` should follow the exit code. Not run as administrator; the
  home folder in a path is shortened to `~` only when spelled as the
  environment spells it.
- Windows: a snapshot costs three requests, one of them only so that a
  password field's value is never asked for; it roughly doubles the time
  (Character Map: 27 elements in 84 to 148 ms). Measure on a large window
  before deciding whether to keep it.
- Windows: display scaling above 100% and owned dialogs (Save As, message
  boxes) are untested. The process now makes itself per-monitor DPI aware; no
  run on a scaled display has checked the bounds.
- MCP 2026-07-28 describes servers as stateless. `offhand mcp` keeps the
  protocol context per request, and keeps the bound window, the snapshot and
  the stop for the life of the process. Decide whether each call should carry
  a session handle instead, which changes the tool schemas.
- `offhand mcp`: a message may hold 1 MiB, a constant and not a setting, and
  a message of exactly that size that ends in CRLF is refused. Nothing limits
  how many `observe` calls a caller makes. An error for a message whose id
  cannot be read carries no `id`, as the MCP schema allows; plain JSON-RPC
  wants a null one.
- `offhand mcp` has not been driven by a real harness. Claude Code read the
  entry `--print-config` prints and showed the right command; nobody has
  approved it there, and Codex, Cursor and OpenCode have not loaded theirs.
  OpenCode's schema now puts servers under `mcp.servers`; an older OpenCode
  may want the former shape. Cursor's documentation address now leads to a
  page named Grok Build that describes the same file.
- Windows, confirmation dialog: the box does not always open in front of the
  window the person is using (4 of 7 watched boxes opened behind it). An
  unseen box gets no answer, so the line is refused. Decide: keep that, or
  draw an own window that stays on top without taking the keyboard.
- Windows, confirmation dialog: nobody has clicked OK on a real box, so a
  yes, and what is in front afterwards, are verified on the fake platform
  only. With a person at the desk, run
  `OFFHAND_PERSON_SECONDS=60 cargo test -p offhand-windows --test dialog -- --ignored --nocapture a_person_says_yes`
  and click OK.
- Windows: an offhand window is known by its process, or by an executable
  with the same file name. A copy under another file name is not recognised,
  and a process whose executable cannot be read counts as not offhand.
- A yes covers the element the person was shown: its role, name and password
  state, and for the focused element, which has no handle, its place on
  screen. A focused element that moved while the person decided is refused
  as stale; one replaced by a twin in the same place is not told apart.
- The question hides text bound for a password field for `type` and `set`.
  A `key` line aimed at a password field still shows its keys.
  `safety.confirm_chars` accepts values as small as 1, which leaves the
  question unreadable.
- A web page names its own buttons, so a hostile page can call a "Pay" button
  "Next". The risk-word rules cannot catch that; decide what else guards a
  click inside a browser (the page's address, the element's role, a
  screenshot shown in the confirmation).
