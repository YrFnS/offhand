# Plan

Status: pre-alpha. The first release is v0.1.0: one archive for Windows and one for Linux, with `SHA256SUMS` (see Install in `README.md`); a Windows build made as the release's is, with the C runtime linked in, ran `offhand doctor` and both tasks of `offhand run` named below on Windows 11. On Windows, `offhand doctor` says whether offhand can work on the computer; `offhand apps`, `offhand displays`, `offhand windows` and `offhand observe` read the screen; `offhand screenshot` saves a picture of one window or one display; `offhand bench` times the steps of reading one window; and `offhand mcp` gives a harness `observe` and `act` on one window. Its `observe` adds a picture of that window on request, or by itself when the window offers few elements, and a point in its `act` is a pixel of that picture. `offhand mcp --read-only` gives a harness `observe` and `status` only and answers every other tool as unknown; it has run in tests that start the server and read no window. `offhand act` runs lines in background and drive mode, on the window and the snapshot that `offhand observe` named, and stays a dry run unless a mode is chosen. A line the safety gate stops opens a question on the machine. In background mode a line acts on a window behind the one in front and leaves that one in front. Six more commands, `toggle`, `check`, `uncheck`, `expand`, `collapse` and `select`, change what is checked, expanded or selected through an accessibility action: the four actions under them took effect on Character Maps through the platform, in front or behind another window, and the six lines themselves have run on the fake platform and in a dry run only. Drive mode posts real mouse and keyboard input, only while the session's window is in front, and its `open` opens an app, a folder or an address. Input that offhand did not post, the person's own or another program's, pauses a drive session until the MCP tool `unpause`: a pointer move another program posted paused a batch, and `unpause` lifted the pause; no batch has been seen paused by a person yet. On a Character Map, drive lines were seen to click, type (letters outside ASCII included), press keys, put keyboard focus on a field, set a value and move the pointer through `offhand mcp`, a click on a pixel of its picture included, and to move and click through `offhand act`. On a test form, the value of a password field was in no output of `offhand observe` and no reply of `offhand mcp`, and typing into the field waited for a person's yes, which nobody gave. A key that makes a character is asked about in a password field as typed text is, and a line that types or presses after a press that can move the keyboard is judged again at that point, on the element that then has the keyboard: both on the fake platform only. A batch that acted says whether its window was seen to change. A web page in Edge was read and acted on as part of its browser's window, through the platform and, on the agent's own desktop, through the `offhand` binary. Pressing Esc twice stops a session for good; two presses another program posted stopped a drive batch through `offhand mcp`, and no key on a keyboard has been tried. `offhand run "task"` is the first slice of offhand's own loop: it reads one window, asks a model, runs the command lines of its reply through the same session and safety gate, and looks again, until the task is done or a limit stops it. Its model is a script of replies in a file (`--script`), or the person's own Claude Code CLI when the config file names it (`harness.name = "claude"`): offhand then starts `claude` once for each reply and takes what it prints. On Windows, asking that harness, it did one task on a Character Map on the agent's own desktop in 3 replies and under 10 seconds, in each of two runs, with the settings as they come. On that desktop `open` of a web address starts Edge on a profile folder of offhand's own, and asking the same harness, `offhand run` opened example.com and said what the link on the page reads, in 3 replies; no other browser has run there, and few other pages. offhand opens one kind of network connection and no other: `offhand run` asks the HTTP endpoint a person names in the config file (`harness.name = "openai-compatible"`, off unless they set it; built, and no real endpoint has answered yet), and the dependency policy and a source test hold the HTTP client to the binary and to one file of it: a crate that brings another client or TLS stack, a second file that names this one, and a line of that file that hands it out each fail one of them. They are rules on the dependency tree and on the text of the source, and no proof that no other way exists. On Linux X11, `offhand windows`, `offhand apps` and `offhand displays` list what the X server shows, `offhand observe` reads a window's elements through the accessibility bus, and `offhand doctor` says which display server it found, whether that bus answers and what drive mode needs there (no XWayland, the two input extensions, the stop key, a window manager that lists its windows); `offhand screenshot` saves a picture of one display or of one window, and the picture of `offhand observe --screenshot` and of the MCP tool `observe` is taken the same way. A window is captured as itself or refused, but for pixels its app has not drawn (see Open questions): whole where the X server keeps a picture of it, as it does under a compositing manager, and otherwise from the screen, only when no window is in front of it; a covered, minimised or hidden window that the server keeps no picture of answers `unsupported`. All of this ran on a virtual X server only (Xvfb with openbox and GTK 3 demo windows) and with no other toolkit; on a real desktop only `offhand doctor` has run, on one Hyprland desktop, where it said that the X server is XWayland and drive mode is refused. In drive mode `offhand act` clicks, moves, drags, scrolls and presses keys on the elements that `offhand observe` lists, and `offhand bench` runs: both ran under Xvfb on a stand-in GTK 3 app, a small script of ours, and not on a GTK demo. `offhand mcp` ran there end to end: tests speak MCP to the built server for `observe` and its picture, background and drive lines, a stale snapshot, the one-window rule, the limits, a gate refusal, the stop key and the pause; and two harnesses, Claude Code and Codex, started it from the entry `offhand mcp --print-config` prints and used `observe` and `act` from the tool descriptions alone (see Interfaces). `set`, `focus`, `check`, `uncheck`, `toggle`, `expand`, `collapse` and `select` run in both modes through the app's accessibility calls (see background), and ran on that stand-in app only. `window` lines ask the window manager to move, resize, minimize, maximize or restore the session's window or bring it to the front. `window front` and `window restore` of a window on another workspace than the person's are refused rather than switch their workspace, and in drive mode `window restore` of a minimized window is refused and names `window front`, which brings the window back: openbox gives a window it brings back the front and the keyboard, and only `window front` takes those. With no window manager a move and a resize ran, and the front, minimize and maximize answered `unsupported`; with openbox all six ran through the platform, and `window minimize`, the refused `window restore` and `window front` through `offhand act` as well. All of that ran under Xvfb, in WSL, and the Linux CI job runs the same tests (see Window control). `type` types any character whatever the keyboard layout, through whichever of the keyboard's first two layout groups is active (see Actions): under Xvfb only, it typed accented Latin, Greek, Arabic and a character outside the Basic Multilingual Plane into a window of ours, read back through the server's layout, and through `offhand act` into a GTK 3 demo's field on the US layout; and through the platform, with the layouts `us,ara` and either group active, Latin letters, digits, punctuation and Arabic letters into that field. A line the safety gate stops opens a question in a window of offhand's own, which a click of a pointer device on the machine answers and posted input does not (see Safety and control): under Xvfb a question nobody answered ended `needs_confirm` at `safety.confirm_millis` and left the session's window the front and the keyboard, a stand-in pointer device answered yes and no; on one Hyprland desktop, under XWayland, a person clicked Yes with the mouse, asked through the platform and not yet through `offhand act`. A click on a point is judged by the window the X server has in front there and the element the app names there: through `offhand act`, a click on a pixel of a harmless button pressed it unasked, one on a Delete button asked, and one on a button under another window was refused. In drive mode its `open` starts an app by its whole name, and an address that the safety gate lets through unasked (a host in `http` or `https`, unless `safety.open_schemes` says otherwise) with the app the desktop sets for its scheme, from the desktop's own `.desktop` and `mimeapps.list` files and with no shell: through `offhand act --mode drive` under Xvfb, a name and an `https` address each started a script of the run's own. A folder, and any other address, are asked about first: the question went unanswered there, the line ended `needs_confirm` and nothing opened, and none has been opened after a yes. The platform call under it does open a folder and such an address; that ran only in tests that start small programs from folders of their own. None of it ran on a real desktop. Every command that reads the screen answers `unsupported` where no X11 display is. macOS has no platform crate: there every command that reads the screen answers `unsupported`.

This file lists every feature offhand plans to build, in build order. Tiers run
top to bottom; inside a tier, areas run top to bottom. A feature outside this
file is added here first ([`AGENTS.md`](AGENTS.md#scope)).

**From** names the projects the feature was learned from: A = agent-desktop,
D = DeskDive, F = Freefall, G = Glide, P = PandaDive. A dash means none of them.

**Win / Linux / macOS** hold one of the three states from
[`AGENTS.md`](AGENTS.md#platforms): `works`, `compiles`, `none`. A dash marks
a row that does not apply to that OS. A v2 or v3 table gains these columns
and Done when its first feature is built; three v2 tables have them so far.

## Order of work

The project owner's order, which comes before the order of the tiers until the
last step is done: steps 1 to 5 of 2026-12-20, and 6 and 7 of 2026-12-22,
which come before other work on the browser. No row for hardening or for
another platform is started before a real model finishes real tasks on
Windows.

1. A real model drives offhand on Windows: the person's harness over MCP, and
   `offhand run` with the person's CLI harness. Done.
2. A browser on the agent's own desktop, on a profile of offhand's own. Done.
3. Speed of a reply: no start-up cost for each one, and lines run while the
   reply still streams where the loop's rules allow it. The start-up cost is
   gone (`harness.standby`); lines that run while a reply streams are not
   built (see the Brain table).
4. A first release: binaries with `SHA256SUMS`, and what "Before the first
   release" lists. Done: v0.1.0.
5. Daily use on the owner's own tasks, and a comparison with the reference
   projects on the same tasks, model and machine, losses included.
   `benchmarks/` holds the tasks, the rules and the scripts for anybody to
   run; no run is published yet.
6. The whole of the Windows desktop as a person uses it: older controls that
   tell their app what was chosen, long lists, trees and texts to their end,
   every kind of click on the agent's own desktop, and lines that name a
   control, so that a task can take fewer calls.
7. Several agents on one computer, so that many jobs run at once. Done: the
   same app for several agents, their list, `offhand stop`, and a browser for
   each, a window with a Stop for each agent, and one session with several
   windows.

A defect that a run shows is fixed as the work goes on. A new feature waits
for its place in this file.

## Decisions

| Topic | Choice |
| --- | --- |
| Language | Rust. The CLI and MCP server are one self-contained binary per OS; the v2 app window is a second program (see App window) |
| License | Apache-2.0 |
| Layout | Cargo workspace: `core`, one platform crate per OS, and the `offhand` binary; beside it `app`, the app window, a workspace of its own with its own lock file and `deny.toml` |
| Brain | None shipped. v1: the user's harness drives offhand over MCP. v2: the user's own key, or their CLI harness. No hosted model service is a default: the person names the service before any screen content is sent to it |
| Perception | Accessibility tree first (UI Automation, AT-SPI, AX), screenshot as fallback |
| Action format | One command per line, run in order |
| Modes | dry-run (default), background, auto, drive; guide in v2. Auto takes real input only for a line background cannot do. The owner's decision of 2026-12-23: whether it may is a setting, `drive.allow`, and the default is `always` |
| The agent's own desktop | The owner's decision of 2026-12-18: the agent gets a place of its own to work, where it opens, uses, moves and closes its own windows while the person's pointer and keyboard focus stay where they are, and the person can watch. Built in v2, before the app window. Windows: background mode gains a second desktop object, which needs no install and no administrator step and is tied to no edition (run on Windows 11 Pro only); offhand never calls `SwitchDesktop`. A Remote Desktop child session would add real input, drag and a clipboard of its own, but needs Pro or better, an administrator step and an account password, so it is not the first route. That is what the outside projects Anode and BgDesk say of it; it was not run, and they are named for the idea only: no code of theirs is used. Linux X11: a nested or virtual X server, and not a second pointer on the real display through XInput2, whose support in the toolkits is uneven (from documentation). macOS can post events to one process and act behind other windows, but has no second pointer or focus, so it can match background mode only (also from documentation) |
| Interface | CLI and MCP stdio server. No window in v1 |
| App window | Slint, the owner's pick of 2026-12-18, for the tray app, the settings window and first-run onboarding. They live in a crate of their own, built as a program of its own, which talks to offhand only through the TOML config file and the `offhand` CLI: the CLI and MCP binary gains no toolkit dependency, and replacing the toolkit means replacing that one crate. Slint was the only candidate that had a tray icon, full form controls, bidirectional text, screen-reader support and a near-native look with no web view. It is used under its royalty-free licence, which asks for a visible attribution; offhand's own code stays Apache-2.0. The guide-mode overlay and the small window that shows the agent's own desktop are not built with the toolkit: they are window attributes and 2D drawing in the platform crates. What would reverse the pick: if every dependency must be under a permissive open-source licence, the choice becomes egui, with Arabic text in the wrong order until egui gains bidirectional text |
| OS order | Windows, then Linux X11, then macOS |
| Linux stack | Raw `zbus` for AT-SPI over D-Bus; `x11rb` for X11 windows, XTEST input and capture; a poll of the keymap for the stop key; XInput 2.1 raw events, through `x11rb`, for the person's own input (offhand's own events are the ones from the XTEST device pair that it announced before posting; no grab, no hook, and no key, button or point is kept) |
| HTTP client | `ureq` for the v2 model loop: a blocking client, so no async runtime is added and the ban on tokio's `net` feature stays. It is in at 3.6.0, read from crates.io on 2026-12-22, with none of its default features: TLS is the system's own through `native-tls`, since the crates of rustls carry licenses the dependency policy does not list (ISC, BSD-3-Clause, CDLA-Permissive-2.0), and on Linux OpenSSL is built into the binary so that it needs no library installed |
| First proof of the model loop | The OpenAI-compatible client is built and tested against a scripted offline model first, and proven against a real endpoint after: a local model server or a hosted one, by base URL |

## Command grammar

One command per line. `T` is a target: `#12` is element 12 of the latest
snapshot, `"Save"` or `button "Save"` is the element of that name, looked up
when the line runs, and `640,400` is a point in screenshot pixels: a pixel of the picture
the MCP tool `observe` last returned for the session's window, counted from
its top left. A session that sent no such picture refuses a point.

| Command | Example | Tier |
| --- | --- | --- |
| `click` | `click #12`, `click "Save"`, `click button "Save"`, `click #12 double`, `click 640,400 right`, `click #3 ctrl` | v1 |
| `move` | `move #7` | v1 |
| `drag` | `drag #3 #9` | v1 |
| `scroll` | `scroll #20 down 5` | v1 |
| `type` | `type "hello\n"` | v1 |
| `set` | `set #31 "Sam"` | v1 |
| `key` | `key ctrl+shift+t`, `key tab*3` | v1 |
| `focus` | `focus #4` | v1 |
| `open` | `open "Notepad"`, `open "https://example.com"` | v1 |
| `wait` | `wait 500`, `wait "Ready"`, `wait "Loading" gone 5000` | v1 |
| `confirm` | `confirm "Send the email to Sam?"` | v1 |
| `toggle`, `check`, `uncheck`, `expand`, `collapse`, `select` | `expand #8` | v2 |
| `window` | `window front`, `window move 100,80`, `window resize 900x600`, `window minimize`, `window maximize`, `window restore` | v2 |
| `hold`, `release` | `hold shift`, `release mouse` | v2 |
| `look`, `say`, `done` | `look screenshot`, `done "Saved"` | v2 |
| `circle`, `arrow`, `box`, `highlight`, `note`, `draw`, `clear` | `circle #42 "Dark mode" red` | v2 |

## v1: core loop, driven by the user's harness over MCP

### Perception

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | Snapshot of one app or window as a numbered element list: role, name, value, state, bounds, available actions. Windows: `offhand observe` prints it. A rich-edit field answers for its value with a paragraph mark after the text, one carriage return that no edit removes; the mark is not content, so the one carriage return that ends the value of a text field or document among the system's own controls (`FrameworkId` `Win32`) is left out, and a line break before it stays. Seen on the field of a Character Map (class `RICHEDIT50W`) on the agent's own desktop, through `offhand mcp --mode background --desktop own`: the empty field read `="\r"` and `="hello\r"` after `set #4 "hello"`, and reads `=""` and `="hello"`. Not run: a rich-edit field of several lines, a field of another framework. A row of a list (a list item or a grid's item) that has no value of its own has its other columns as its value (next row). Linux X11: the elements come from AT-SPI over D-Bus. The accessible frame of a window is looked for among the apps of the process behind the window, by the window's title and its place: a frame with the title is the window only where its place is the window's too, or where the app gives no place; where that leaves several frames or none, the window is refused with `unsupported` and nothing of it is read. The whole tree is read, level by level, in two or three round trips a level. Ran in WSL Ubuntu 26.04 under Xvfb with openbox, GTK 3.24.52 and at-spi2-core 2.60.4: `offhand observe` printed the main window of `gtk3-demo` (188 elements) and the window of `gtk3-widget-factory` (260 elements), by `--window` and by `--app`, in text and `--json`. In the widget factory a button, toggle buttons, check boxes and radio buttons (checked, not checked, mixed, each also greyed), fields with their text, a slider with its value and a combo box were read with role, name and state, and in the `gtk3-demo` list box a list of 388 rows; the bounds of both frames were the ones `xwininfo` gave. One run of the command, release build, the fastest of 15 (of 5 for the list box): 35 ms for 188 elements, 44 ms for 260 and 1.36 s for the list box window's 12,036; the middle run took up to three times that, on a computer that was in use. An app halted with `SIGSTOP` ended the read of its window with `io` after `limits.request_millis` (1500 ms in that run), and the window of another app was read in 6 ms meanwhile. The list box demo, killed 0.3, 0.6 and 0.9 s into `offhand observe --json` of its window, ended the command with `io` and exit 1 each time, with the words that the app went away, and no part of the window printed. The tests that read these windows run in the display step of the Linux CI job, which has not run them yet. LibreOffice on GTK 3 leaves the height of its menu bar out of the places in a document window, and they are put right: a click on cell A4 of a sheet selected A4. Not run: GTK 4, Qt, Chromium, Electron, a real desktop (see open questions) | A G F | works | works | none |
| [ ] | Everything a long list, a tree or a long text holds. A snapshot says `scroll 40%` of what goes on and gives a row its other columns, as they stand on screen, as its value. `set #8 "Row 400"` on a list that lists `set` brings the row of that name on screen and selects it; a row that the snapshot holds, on screen or not, is selected by name. `observe` with `within` and `from` (`--from`) gives a whole text, over MCP in pieces of `limits.text_piece_chars`, never that of a field for a password or card details or of what holds one. Known limits: a system list view lists no `set`, since every row of it is read, and the columns of its rows have `limits.request_millis` in all, those on screen first: a row they were not read of says `columns-unread`, and a line how many there are. The system's list knows a row by its place alone, so in a list that changes during a read each row takes the columns that came with its own name; one whose name did not come, or is not the only one, says `columns-unread` too. Where only rows of one name change places, nothing tells that they did, and one can have the columns of another beside its own state. On the agent's own desktop an app that answers has 15 times `limits.request_millis`, 45 s by default, for one request about a whole window, and a list of 5,000 rows and six columns came back in 14 to 15 s, 4 reads of 4 (12 to 48 s on a busier computer, where it had 60 s); `select` by name there reads the window twice, to find the row and after the act, each as long as an `observe`; a virtual list of 20,000 rows failed after 49 s in the review; a list whose window its app makes anew during a read (Windows Forms does when `Sorting` changes) fails that read, and the next one has it; on the person's it has that time once, which by reading the code is too short for thousands of rows. Linux: no `scroll`, and the value or the name as the text. On the agent's own desktop row 4,321 of 5,000 in a WPF list was selected by name, a row three levels down a tree too, and 200 KB came back from a text box byte for byte | A | works | compiles | none |
| [ ] | Snapshot-scoped refs: a ref from an older snapshot is refused with `stale_ref`. `offhand mcp` refuses them. Two runs of `offhand act` share no memory, so `offhand observe` prints a mark of its snapshot, a 64-bit hash over the window's handle and each element's number, role and name, and `offhand act --snapshot <mark>` runs nothing and answers `stale_ref` when the window no longer reads that way. Windows: an old mark and a wrong mark were refused, and in drive mode an old mark left the pointer where it was; through `offhand mcp`, a batch that named the snapshot before the current one was refused. Linux, through `offhand mcp` on Arch Linux under Xvfb with openbox, GTK 3.24.52, at-spi2-core 2.62.2 and a Python GTK 3 stand-in app (`crates/offhand/tests/linux_mcp.rs`, `linux_mcp_gate.rs`; each reads the app's own state file or a second `observe`, not the server's word): `act` with snapshot 1 after snapshot 2 was observed answered `stale_ref` and the app counted no press; the same line with snapshot 2 ran and the app counted one. | A G | works | works | compiles |
| [ ] | Snapshot filters: interactive elements only, subtree of one element, chosen app or window. Windows: `offhand observe` takes them. Linux X11, by hand on the `gtk3-widget-factory` window of the first row: `--interactive` printed 151 of its 260 elements, `--within` a combo box with what is under it, and `--window` and `--app` the same lines | A | works | works | compiles |
| [ ] | Snapshot text is one short line per element; JSON only on request. Windows: `offhand observe`. Linux X11: the same command, on the windows of the first row | – | works | works | compiles |
| [ ] | Snapshot size cap, a setting; a cut snapshot says where it was cut. On Linux, of a table with more than 2000 cells only those in view are read, an empty one only when it is focused or selected, and the table's value says which rows and columns they are. Over the cap the elements on screen are kept first, and an element that says nothing is never listed. Windows: `offhand observe`. Linux X11, by hand on the `gtk3-demo` list box window at the default of 500: the text ended with `cut after #500: 500 of 12036 elements`, and the JSON held `cut_after: 500`. The platform reads the whole tree before core cuts it, as on Windows, and stops by itself only at 50,000 elements, a constant | F G | works | works | compiles |
| [ ] | Snapshot of only the elements matching a text or role, so finding one control needs no full snapshot. Windows: `offhand observe --text` and `--role`. Linux X11, by hand on the `gtk3-widget-factory` window: `--role checkbox` printed its check boxes and `--text entry` the fields that hold that text | – | works | works | compiles |
| [ ] | Web pages through the same tree: the active tab of Chrome, Edge and Firefox, in the user's own profile. A browser builds a page's elements only once something asks, so Windows reads a browser-engine window again until its page is in the tree, at most `web.page_reads` times with `web.page_pause_millis` before each further read. Edge 159 on a temporary profile, one small local page, through the platform: the first snapshot held the page (89 elements, 41 of the page), and a button, a link and a check box were pressed and a field set, with the window in front and behind another. Edge 159 on the agent's own desktop through `offhand mcp`, on example.com and iana.org/help/example-domains: each snapshot held the page's headings, paragraphs, list items and links in page order, and a `text` element with no capability prints its name up to `limits.snapshot_plain_text_chars` (300) where every other name and value keeps `limits.snapshot_text_chars`. Not run: Chrome, Firefox, the user's own profile, a loading page, `offhand observe` against a browser (see open questions) | – | works | none | none |
| [ ] | Password field values are never read, and the details of a payment card are never listed: core drops both, the second by the field's name (a picture of the window still shows its digits), and so it does the text of a text field that is called a password, which is what a page that shows one makes of it; Windows does not ask for the value of a field it marks as a password. Windows, on a Windows Forms test form with a plain text box and a password text box holding a dummy string: `offhand observe` listed the password box as a field with the word `password` and no value (`value: null` and `state.password: true` in JSON), and the plain box with its value; the dummy string was in no output of `offhand observe` and in no reply of `offhand mcp`. That Windows never asked for the value rests on the code; the run saw only what came out. Not run: a password field of another framework or of a web page. Linux does not ask for the text of an element whose role is password text, nor of anything inside one. Linux X11, through the platform on the Entry Buffer window of `gtk3-demo`, whose two fields show one text and one of them hides it: after the test wrote a dummy string into them over the accessibility bus, the snapshot held the string once, as the value of the field that shows it, and the other field was marked as a password with no value. Not run there: through `offhand observe` with a text in the field, another toolkit | G F | works | works | none |
| [ ] | Screenshot of a display or window as PNG, with a maximum size and display choice. Windows: `offhand screenshot` takes a window as itself, also when it is covered or off screen, or one display; the longest side is the setting `screenshot.side_pixels`. The MCP tool `observe` sends a picture of the session's window in its reply (next row). One display at 100% is all that has run. Linux X11: `offhand screenshot` takes one display, which is its rectangle of the root window, or one window, as itself or refused, but for pixels its app has not drawn (see Open questions). Where the X server keeps a picture of the window (a compositing manager redirects it, or it has a depth of its own, as a window in 32 bits has), that picture is read and the window is whole, also covered or partly off the screen. Where it keeps none, the screen is read where the window is, only when no window is in front of it and no compositing manager runs (no program owns the selection `_NET_WM_CM_Sn`): a covered window answers `unsupported`, so does any such window under a compositing manager, and of one partly off the screen the part on it is the picture. A window that is not shown (minimised, on another workspace, unmapped) answers `unsupported` either way. The picture is of what the app draws in, without the window manager's frame, and its alpha is not read. Under Xvfb with openbox the built binary wrote a `gtk3-demo` window as a PNG of 810x656 pixels and the display as one of 1280x1024, in text and `--json`, and the window at 200x162 with `screenshot.side_pixels` at 200; the cases above ran against the platform in tests on that server, and with a compositing manager (xcompmgr) by hand only. Not run: a real desktop, more than one display, any other compositing manager (see Open questions) | D G A | works | works | compiles |
| [ ] | Automatic screenshot when the tree exposes too few elements. The MCP tool `observe` adds a picture of the session's window when the snapshot offers fewer usable elements than `screenshot.few_elements` (10; 0 means only on request), and whenever the caller passes `screenshot: true`. Usable is an element below the window itself that accepts a command or has a name or a value; a title bar's buttons count, and a window's frame alone gives 6 on Windows. The reply holds the snapshot's text, one line with the picture's size, the rectangle of the screen it shows and the scale, then the picture as PNG. A capture that fails gives a line that starts `no picture` and is no error. Only the window the session is bound to is captured; nothing is written or kept. The picture gets what the finished reply leaves of the 1 MiB a message may hold, and one too long is made smaller, at most 8 times, each time to three quarters of each side; with room for no picture the window is not captured. Windows, one hand run through `offhand mcp` on a Character Map, on request: three content items, a PNG of 491x437 pixels and 15,379 bytes, a message of 21,837 bytes, 368 ms. A later run through `offhand mcp`: on a test form at the default settings, `observe` with no `screenshot` argument sent three content items (the text, the line about the picture, a PNG of 336x149 pixels and 3,419 bytes), as the form offered 8 usable elements, 6 of them its frame's and 2 fields; on a Character Map with `screenshot.few_elements` at 100 a picture came by itself (491x437 pixels, 15,520 bytes), and at 0 the reply was text only. These took 0.07 to 0.14 s. Not run: a picture made smaller from real pixels, a scaled display, a harness that shows the picture. Linux X11, hand runs through `offhand mcp` under Xvfb on a `gtk3-demo` window: on request, three content items with a PNG of 810x656 pixels and 38,860 bytes, in 47 ms; with `screenshot.few_elements` at 100000 and no `screenshot` argument the same picture came by itself, in a message of 60,638 bytes; at the default settings the reply was text only, as the window offers more than 10 usable elements. Not run there: a window that offers few elements at the default, a capture that fails, a picture made smaller to fit the message. `offhand observe` on the command line adds no picture | G | works | works | compiles |
| [ ] | Screenshot pixels mapped to screen points, DPI and multi-display aware. Core maps a pixel to the screen point in its middle; `offhand screenshot` prints the captured rectangle and the scale, and so does the MCP tool `observe` before its picture. A point in `act` is mapped this way, into the window as it is listed when the line runs (see "Raw coordinates" below). Windows, through `offhand mcp` in drive mode on a Character Map in front, at 100% with the picture not made smaller: `move 163,218` put the pointer exactly where the mapping said, and `click 351,351`, a pixel over a button in the picture, pressed that button. Not run on a scaled display, with more than one, or with a picture made smaller (fake platform only). Linux X11: a pixel of a picture as captured is a screen point, since X has one grid of pixels for the desktop and no scale for a display (`Xft.dpi`, which `offhand displays` gives as the scale, changes no coordinate). `offhand screenshot` printed `scale 1 1 points per pixel` for a window of 810x656, and `scale 4.05 4.049382716049383` for its picture of 200x162. The Linux paragraph below replaces the claim that nothing acts on a window there. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), through `offhand mcp --mode drive` (`linux_rows_cli.rs`): `move` to a pixel of the picture put the X server's own pointer at the window's corner plus the pixel times the scale, at scale 1 (picture 320x240 of a 320x240 window) and at scale 2 with `screenshot.side_pixels = 160` (`move 80,40` went to the point in the middle of the pixel, one point past the corner); `displays --json` listed 1 display at 100%. A click on the pixel in the middle of `Press` pressed it, by the app's own count (`linux_rows_cli.rs`, see Risk rules). Not shown by one Xvfb screen: more than one display, a scale other than 100% | G F | works | compiles | compiles |
| [ ] | List running apps, windows and displays. Windows: `offhand windows` lists the windows, `offhand apps` the running apps that have a window (name, process id, how many windows) and `offhand displays` the displays (number, bounds, scale percent, primary). Ran with one display, 2560x1440 at 100%; not with more than one display or a scaled one. Linux X11: the windows are the ones the window manager lists in `_NET_CLIENT_LIST`, with the place and size of what the app draws in; an app is the process a window names in `_NET_WM_PID`, under the file name of its program, and a window that names a process that is not there counts for no app; the displays are the RandR monitors, and since X11 keeps no scale for a display, the scale of each is the desktop's `Xft.dpi` (96 is 100%), or 100% when it is not set or is outside 48 to 480. A window handle is taken only while the process that was behind the window when it was listed still is. Ran in WSL Ubuntu 26.04 under Xvfb, 1280x1024, with openbox and one `gtk3-demo` window: the window, its app and the one display were listed, and the window's handle was refused once the demo was stopped. By hand there: with `Xft.dpi` written to the server's resources, 144 gave 150%, 48 and 480 gave 50% and 500%, and 0.4, 1e300 and 481 gave 100%; a window whose `_NET_WM_PID` was set to a process that is not there stayed in `offhand windows` with no app name, and `offhand apps` left it out. The two display tests fail in CI (`OFFHAND_REQUIRE_DISPLAY`) unless they see the window, its app, a display and the keyboard on the demo window; a display the server calls primary and a scale other than 100% stay `NOT VERIFIED` in them, as Xvfb gives neither by itself. Not run: a real desktop, more than one display, a display the server calls primary, a scale a desktop set, a window without `_NET_WM_PID` | A | works | works | none |
| [ ] | After a batch, wait for the screen to change with bounded retries before reporting. After a batch that acted, core looks at the window again, up to `limits.change_looks` times (0 turns it off) with `limits.change_pause_millis` between two looks, and the result says changed, unchanged, unknown or not looked, with the number of looks: the last line of `offhand act` and of the MCP tool `act`, and `screen` in `offhand act --json`. A look reads again the elements the snapshot listed, not the whole window, so an element that newly appeared is not seen. The MCP tool `act` then ends its answer with the window itself, read until two reads `limits.settle_quiet_millis` apart are the same, for `limits.settle_most_millis` at the most (the idea of Glide's `SettleTracker` and agent-desktop's `--wait-for`), so no `observe` has to follow it. A window with more elements than are printed is read whole once, then only what is on screen of it is looked at until two looks are alike, and it is read whole again only if it moved meanwhile, and looked at once more; after a batch that changed nothing one such look says that the snapshot still holds, and the answer says that it is what is on screen that reads as before. Windows does this in one request; Linux reads the window whole each time, as before. Windows, a Character Map of 28 elements, medians of 10: a click whose change shows at once was seen at the first look in 10 to 15 ms; a batch that changes nothing took about 350 ms, 300 of it the pauses. Through `offhand mcp --mode drive`, a click was seen at the first look, and a `scroll` over a grid that ignores the wheel answered `no screen change seen in 3 looks` in 0.36 s. Not measured on a large window. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), `offhand act --mode drive --json` on the stand-in app (`linux_rows.rs`): a click that ticks a box was `changed` at look 1 and the app's file said it was ticked; a click on a button that already has the keyboard was `unchanged` after 3 looks, after 2 with `limits.change_looks = 2`, and `not_looked` with 0. Pauses were not timed on Linux, and a window with many elements was not run | G | works | works | compiles |

### Actions

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [x] | Parser for the v1 commands in the grammar table. Linux: `crates/core/tests/grammar_golden.rs` (4 tests: every golden line, canonical forms parse back, a batch names the failing line, a batch over the limit) passed in `cargo test --workspace --locked` on Arch Linux, rustc 1.100.1, 2026-12-20; it holds no OS code, and CI runs it on Ubuntu | G F | works | works | compiles |
| [ ] | Batch: several lines in one call; a failure or refusal drops the rest. `offhand mcp` runs them, and so does `offhand act` in background and drive mode. Linux, through `offhand mcp` on Arch Linux under Xvfb with openbox, GTK 3.24.52, at-spi2-core 2.62.2 and a Python GTK 3 stand-in app (`crates/offhand/tests/linux_mcp.rs`, `linux_mcp_gate.rs`; each reads the app's own state file or a second `observe`, not the server's word): a batch of a click and a `type`, and one of a click and a `wait`, ran line by line. | A G | works | works | compiles |
| [ ] | An older Windows control tells its app of what offhand does to it, as it does after a click. UI Automation changes such a control and its app hears nothing: a tab was marked while the page shown stayed the old one. A tab, an item of a list box, an option and the text of a combo box now go by the control's own messages, once each, and a tab the app keeps is reported. An option named by `set` is found letter for letter, and one with a risk word waits for the person, as a click on it does; one the closed list lacks is looked for by opening the list, which is closed again and, when nothing is chosen, shows its old choice or the one its app made meanwhile, but not in background mode on the person's desktop. A press on a row of a list view selects it, where UI Automation double-clicked it with the real mouse. Ran on hidden desktops on plain Win32 windows with version 5 and 6 of the controls and on Windows Forms of .NET Framework 4.8 and .NET 11. Refused, with what to do instead: a tab drawn as a button, a column header, the check box beside a tree's item. Known limits: up-down buttons answer and do nothing; a date picker has no `set`, since its app cannot be told; options an app adds only after its list has opened are not found; a list held back by a box of its app stays open when offhand has ended before the box is closed; the old choice can be lost when the app blocks for 10 s as its list opens, and the list can stay open when the app handles other messages in the middle of that (`DoEvents`); a pressed option is answered as done when the app shows a box as the list closes, though the app may never hear of the choice; 600 rows of a table take 3 to 4 s to read. Not run: MFC, a 32-bit app, the person's own desktop | A | works | none | none |
| [ ] | A line calls its element by name, `click "Save"`, with its role in front where two share a name. The name is looked up when the line runs, for up to `limits.name_millis`, in the window the last `open` before it brought; it must fit one element, or nothing is done and those like it are listed, and the gate judges the element that was found. `wait "text"` goes on once the window shows the text, or with `gone` once it does not, and `act` with `text` answers with the elements that hold it. Windows: one batch in background mode on the agent's own desktop opened Character Map, waited for a text and pressed a button by name | A | works | compiles | compiles |
| [ ] | An element is re-checked just before acting and refused if it changed or is disabled. In core, and Windows answers the read; `offhand mcp` reaches it. Windows, through `offhand mcp --mode drive` on a Character Map: a `click` on an element the read found disabled was refused (`#27 is disabled`) and nothing was posted. A test script's mistake named that element, and which one it was is inferred (the disabled Maximise button), not known. A later run through `offhand mcp` on a Character Map: after `observe` gave snapshot 1, calls outside the session changed what element 9 was (another character chosen); `move #9` with snapshot 1 answered `stale_ref: #9 is no longer what the snapshot listed; observe again`, and `click #7`, unchanged, of the same snapshot still ran. Linux, on a stand-in GTK 3 app under Xvfb, through a probe over core's session: a `click` on a disabled button was refused (`#5 is disabled`), and after a click changed a label, a `click` on that label of the same snapshot answered `stale_ref: #3 is no longer what the snapshot listed`; `offhand act --mode drive` clicked elements the same way. A text field the app had destroyed, which GTK 3 goes on answering for with its old role and no state at all, answered `stale_ref` when read again. The element that has the keyboard is found without its text being read: core judges it by what it is, and the text of an editor may be a whole document. Not run on a GTK demo: the display tests that read the same there run in CI only | G F | works | works | compiles |
| [ ] | Typing is layout-independent (Unicode input), with pacing. Windows types each character as a Unicode key event and waits `drive.type_pause_millis` after it; text with accented, Arabic and non-BMP characters was read back as typed from a Character Map field, through the platform. Through `offhand mcp --mode drive`, after `type "offhand"` a Character Map field read back with `offhand` added: seven ASCII characters on one layout, which say nothing about the layout. A later run, through `offhand mcp --mode drive` on a Character Map in front with the US English keyboard layout (1033): after `type "é λ ع 😀"` the field read back the same seven code points in order (U+00E9, U+03BB, U+0639 and U+1F600, a space between each), then the carriage return that field always ends with, in 0.05 s. So an accented Latin letter, a Greek letter, an Arabic letter and a character outside the Basic Multilingual Plane arrived on a US English layout. Not run: another keyboard layout, the caret of a right-to-left field, an app that takes key events differently. Linux X11 has no event that carries a character, so each character is a key through XTEST, chosen when the character comes (core sends a line one character at a time) on the layout, the modifiers and the layout group as they are at that moment: a key that gives the character in the active group with nothing held, or with Shift where it gives it on its second level; any other character goes through a spare key, a key code the layout lists no keysym for, lent the character's keysym (Latin-1 by its code, any other as `0x0100_0000` plus its code). The active group is read from the X server before each character (bits 13 and 14 of the modifier mask a pointer query answers with, where the keyboard extension keeps it, a latched group counted in), so a group that is locked, latched for one key or changed between two characters changes which key is pressed and not what is typed. The core protocol says what a key gives in the first two groups only: with a third or fourth group active a character is `unsupported` and not typed. A lent key stays lent after its press: a character lent already is typed on its key again, each other one takes a spare key that was not lent before, one given back since included, and all are given back together, only once the settle time `drive.type_settle_millis` (200 ms) has passed since a lent key was last pressed. An event that is not text gives them back where that time has passed and no `key` line holds one of them down, and is posted at once with them still lent otherwise; the start and the end of a batch, and the drop of the platform, a panic included, wait for what is left of it and then give back. A `key` line presses a lent key where the layout has no other key for its letter, as `key a` after a typed `a` on the Russian layout: its release goes to the key its press went to, whatever the layout gives by then, the key is in the mark while the line holds it, and its press starts the settle time anew (ran under Xvfb with `setxkbmap ru`, the settle time at 800 ms and the key held for 1200 ms; before that, the release found no key once the lent one was given back, and key 248 stayed down). Nothing waits where no key is lent or the time has passed, and no event waits, so the stop key, the person's input and the window in front are looked at between events as before. The one wait is slept whole inside the platform call that ends the batch or starts the next, since core's looks cannot run inside a platform call: nothing is left to post then, the watch on the person's input has ended, and the watch on the stop key goes on recording. So a batch whose last lent press is younger than the settle time ends that much later, and no other batch does: through `offhand act --mode drive`, `type "café λ ع"` took a median of 270 ms over 40 runs with the default and 82 ms over 20 runs with the setting at 0. So the wait `drive.type_pause_millis` after each character does not time the lend: it only paces the keys, as on Windows, for an app that reads them slowly. What a slow reader can still get wrong: once every spare key was lent (Xvfb's US layout leaves 18), the one pressed longest ago is lent anew at once, with no settle wait, and a reader that has not yet read that press reads the new character in its place; and a reader further behind than the settle time when its batch ends reads nothing for a press whose key was given back. A spare key is not known to be no key of a keyboard: the one Xvfb leaves last, 248, which is lent first, is the code of the kernel's `KEY_UNKNOWN`, and pressed by the person while lent it would type the lent character and count as their input. A line break is Return and a tab is Tab, and any other control character is `unsupported`, as on Windows. A character that needs a key the layout lacks (Shift, or a spare key when none is spare and none is lent) is `unsupported`, as is one that comes with a third or fourth group active, and a modifier held or locked (Num Lock aside, Caps Lock only on a letter with a case) refuses it; each of these three errors names the character and says that it and the rest of the line were not typed and that what the line has before it was. Each press, of Shift and of a lent key too, is announced to the watch on the person's input, and the announcement is taken back when the post fails. A character typed on the key that is the stop key is not taken for a press of the stop key: its watch does not look at the keyboard between that press and its release. A process that is killed gives nothing back, and one killed with `KILL` cannot: while a key is lent, Shift is held or the key of a typed character is down, the root window carries that process's own mark (the property `_OFFHAND_LENT_` with the process id: the two keys held down, Shift and a character's, then each lent key and its keysym), written before the key changes or goes down and taken away after it is given back or let go, so two offhands on one display do not write over each other. Where a batch starts, and before the first event of a platform that posts outside a batch, an offhand looks for the marks of processes that are gone (no folder in `/proc`, or one whose `stat` says the process has exited and its parent has not taken that yet), lets go of the keys such a mark says were down, empties the keys it says were lent, and takes the mark away. A mark is no proof that an offhand wrote it, since any program on the display can write one. So a key is emptied only while it still lists the character the mark names, on both levels and nothing else: a key that gives Backspace, or one of the number pad, is left alone whatever a mark says, as a `type` line lends characters only. And a key is let go only where it lists Shift, Return, Tab or a character, the keys a `type` line presses, so never Ctrl or Alt. What a forged mark in a dead process's name can still do: let go of Shift or of a character's key that another program holds through XTEST (a key held on a real keyboard was not tried), and empty a key of the layout that lists one character alone, the same on both levels (Xvfb's US layout has none). Any program on the display can do both itself, through XTEST and a layout request. Each offhand process that types names one atom on the X server, which keeps it until it restarts. Until a batch starts, the lent key codes give their characters and a key left down stays down, a character's key repeating; by hand, `setxkbmap -layout` with the person's layouts empties the lent keys and leaves Shift down (ran under Xvfb), and letting a key go by hand was not tried. Ran under Xvfb (X.Org 21.1) only, in WSL. With no window manager, on a window of our own that a second connection read each key press of through the server's layout: `Hello, wörld! é λ ع 😀`, a tab, `A~` and a line break arrived as typed with a wait of 30 ms, the watch reported no input of the person's, the layout read the same once the batch ended, and the character lent next took a key none of those five lent ones had; a reader 40 ms late to each press, with the default wait of 5 ms, read `aλعλ😀é!ب1` as typed in each of 20 runs in a row; with Shift held by another client, and with Caps Lock on, a letter was refused and not typed, and with Caps Lock on a digit and an Arabic letter were typed; with `a` as the watched key, 300 typed `a` gave its watch no press, and a press another client held gave it one; a child that lent a key and held Shift was ended with `TERM`, `INT` and `KILL`, each time both stayed, and both were undone: after `TERM` by a new platform before its first typed character, after `INT` and `KILL` by the next batch start of a platform that had typed already; a child killed with `KILL` while it held `a` down as a typed character's key left it down and repeating into the window, the next batch start let it go, and no press arrived in the second after; with two processes lending at once both marks stayed, and once the first was killed its key was emptied and its Shift let go while the second's key and mark stayed; a mark written in a dead process's name that named the Backspace key, a number-pad key and the key of `a` as lent, and one that named Ctrl, held by another client, as down, changed no key and left Ctrl down, and one that named `a`, held by another client, let it go; a client that watched the root window and the typed-into window got each mark before the layout change and the key press it covers, and its removal after them. With the settle time at 400 ms, a reader 40 ms late read `aλé` whole where the batch ended right after it, the end waiting at least three quarters of that time, and where a `key enter` followed at once, posted in under half of it with the keys still lent; a batch end with no key lent, and one whose lent key had settled, took under half of it; a Shift press within the settle time left the keys lent and one after it gave them back first, and a batch start gave back what an earlier batch had left; a lent key that another client changed was left as that client made it, and its character went through another spare key. Through `offhand act --mode drive` into the GTK demo's field, with the default settle time: `type "café λ ع"` as a batch of its own read back whole in 40 of 40 runs, and `type "aλé"` with `key enter` after it in one batch in 40 of 40; with 12 busy loops on 12 cores, 40 of 40 each again, the batch taking a median of 432 ms and 338 ms. The typing display tests passed 20 times in a row with that load and 20 times without it; before each of them kept one connection of its own to the X server through the test, 8 of 20 loaded runs failed where a test's first connection was reset while the server started anew, none of them on a character. With openbox, into the field of a GTK 3 demo (`gtk3-demo --run=entry_buffer`) with `setxkbmap -layout us,ara`, through the platform: `hello 123 A! مرحبا، ع q?` read back exact with group 2 locked and again with group 1 locked, and each of `q`, `!`, `1` and `ع` typed with group 2 latched, then a `q`, read back as typed; with `us,ara,gr` and group 3 locked, `a` was refused as `unsupported` and the field stayed as it was. Through `offhand act --mode drive`, on the US layout, `type "é λ ع 😀"` read back from the same field. Not run on Linux: a real desktop, GTK 4, Qt, an input method, a pending dead key, XWayland, a layout with no spare key or with fewer spare keys than a text has lent characters, a reader slower than the GTK demo under load (see open questions) | G F D | works | works | none |
| [ ] | `set` verifies focus landed in the field before replacing its contents. Where an accessibility action writes the value, which is every field `set` is listed for, no keyboard and no focus is involved. A field that only the keyboard writes, as those of a page in Chromium on Linux, is typed into, in auto and drive mode only (`session/fill.rs`): the window is asked which element has the keyboard before the key that selects the text and before each character, and the line ends where that element is no longer the named field, where the field does not show the character typed last within 15 looks (about 0.4 s in Chrome) and so nothing says that the page read it, or where the field at the end does not read as the text. A secret is never read, so there neither of the last two is seen (see open questions). It is judged as `set` and as `type`, on a combo box by the option it may choose too, and obeys the limits of both; a text with a line break or a tab is `unsupported` there. In Chrome 159 on GitHub's Ubuntu machine (Xvfb, 2026-12-23) every step of a script came out as expected by the page's own title, a field with the address bar open, one that cuts, one that moves the keyboard on and one that does so after two busy seconds among them. The risk the row names stays in a click, and on Windows in `focus`, followed by `type` or `key` (see open questions) | G | none | compiles | none |
| [ ] | `open` resolves app names, folders and web URLs; an ambiguous name opens nothing. Drive mode only; background answers `needs_drive`. Core tells an address, a folder and an app apart by how the text is written, never opens a `file:` or `shell:` address, and picks an app by its whole name; `limits.open_names` bounds how many names an error lists (0 lists none). Windows picks among the Start menu's names and launches the picked item by its own identity, so no text built from a name reaches the shell, and every shell call is bounded by `limits.request_millis`. Character Map was opened by name on the real desktop, through the platform: the call took 250 to 340 ms and its window was listed about 1.4 to 1.6 s after the call; a part of a name and an unknown name were refused and started nothing. Not run on a real desktop: a folder, an address, a packaged (Store) app, an `open` line in a drive session. Linux X11, drive mode only: an app is a `.desktop` entry of the `applications` folders of `$XDG_DATA_HOME` and `$XDG_DATA_DIRS`, the more preferred folder deciding an id, picked by its plain `Name` among the entries the desktop lists (not `NoDisplay` or `Hidden`, of the type `Application`, with its `TryExec` program there, and shown in `$XDG_CURRENT_DESKTOP` by `OnlyShowIn` and `NotShowIn`). A file that cannot be read as an entry (it does not open, is not UTF-8, or is longer than 256 KiB, and none is read cut short) still takes its id and starts nothing, so a copy in a more preferred folder that hides an app hides it whatever else its bytes are. Files are looked for six folders deep, and a link to a folder under `applications` is not followed, so links that lead back up add no ids. A folder and an address go to the entry that the `mimeapps.list` files set for `inode/directory` or `x-scheme-handler/<scheme>`, in the order of the XDG MIME Applications specification, or without a default to the most preferred associated one; none is `unsupported` and names the kind, and a `mimeapps.list` longer than 1 MiB counts as not there. `xdg-open` is not used, being a shell script: the entry's `Exec` line is read by offhand's own parser, field codes filled, the folder's path or the address one argument of it, and a line that only a shell could read is refused, as are `Terminal=true` and an entry started over D-Bus only. The program is found as `TryExec` is: by its whole path, or by its name in the folders of `$PATH` that are named by a whole path. A program named by a path that is not whole (`sub/prog`, `./prog`) is `unsupported` and one that is not there is `io`, so nothing is run from the folder offhand happens to run in. It is started directly, in a process group of its own, with no input or output. The wait for all of it ends with `io` at `limits.request_millis`; the start itself is not bounded, and what else it leaves undone is under Open questions. Through the `offhand` binary the safety gate comes first: an app's name and an address it lets through unasked (a host in `http` or `https`, unless `safety.open_schemes` says otherwise) open, and a folder or any other address is asked about, which on Linux ended `needs_confirm` when this ran, because Linux could not ask the person yet (it can now: see the confirmation dialog row), so the binary then opened no folder on Linux, though the platform call did. Ran through `offhand act --mode drive` under Xvfb, with openbox and a GTK 3 demo window as the session's window and `.desktop` files of the run's own: `open` of a name started its script; `open "https://example.invalid/page"` started the script set for `https` with the address as its one argument; a folder, an `ftp:` address and a `mailto:` address each ended `needs_confirm` (`they could not be asked`) and started nothing; a part of a name was `invalid_command` and listed four names. The rest ran in tests on Linux only, through the platform call, from `.desktop` and `mimeapps.list` files of the tests' own: they started `touch`, `cp` and `mkdir` with the arguments read back, and a script that wrote down what it was started with (`/dev/null` for its input and both outputs, and a process group of its own); a `.desktop` file that never answered ended the call with `io` at the limit. Not run: a real desktop, a real file manager or browser, `offhand mcp --mode drive`, XWayland. By reading and not by a run, an `open` line on XWayland would end `refused` and not `unsupported`: the platform's watch on the stop key answers `unsupported` there (`xwayland`), and core answers `refused` for a session whose stop key cannot be watched | G F | works | works | none |

### Modes

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [x] | dry-run: prints the planned actions, posts nothing; the default. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), `offhand act` through the built binary on a stand-in GTK 3 app (`crates/offhand/tests/linux_rows.rs`): with no `--mode` and with `--mode dry-run` it printed `dry-run` and a decision for each line (`key ctrl+q` was `confirm`), and the app's own state file showed no press and no key; with `default_mode = "background"` in the settings file the same command ran in background mode and the app counted one press. A dry run reads no screen, so it judged no button's label. | F G | works | works | compiles |
| [ ] | drive: real mouse and keyboard input, opt-in per session. Core lays out the events and releases what it holds, and refuses a line when the session's window is gone, is not in front, or does not hold a point the line moves the pointer to; the refusal for a window not in front names `window front`, and `window restore` before it when the platform reads the window as minimized (core, on the fake platform). It reads the window before every event, so a line ends where its window leaves the front. A `type` or `key` line also ends (`stale_ref`) where a window that the session's window owns, such as a dialog, takes the keyboard or gives it back, on Windows and Linux; on Windows that has not run with real keys (see open questions). With `drive.pointer_speed` set, a pointer move is laid out as the steps of an eased way, each such an event (see Eased pointer travel). The one exception is the Ctrl that `window front` may press while the window is behind, only with the setting `drive.front_tap` on (see Window control). A `scroll` that names neither an element nor a point is refused. The person's own mouse or keyboard pauses the session (see Safety and control). Windows refuses a character and the press of a key while Ctrl, Shift, Alt or the Windows key is down and offhand did not press it. Windows posts the events with `SendInput`, each with offhand's mark: pointer, click, wheel, keys and typing were seen on a Character Map through the platform. Through `offhand mcp --mode drive`, on a Character Map in front on one display at 100%: `click #5` pressed a button; `type "offhand"`, then `key end` and three `key backspace`, changed a field as sent; `set` wrote a field's value and left the pointer where it was; `move` and `click` on a point landed where the picture showed; a `scroll` ran and nothing was seen to change, as Character Map's grid ignores the wheel. The click by number, the typing, the keys and the `set` took 0.01 to 0.06 s a call, the scroll 0.36 s with its looks. Through `offhand act --mode drive`, `move #5` and `click #2` ran and the grid's selected character changed. A second run through `offhand mcp --mode drive` on a Character Map: after a `click` on the grid moved keyboard focus off a field, `focus #4` put it back on the field (the next snapshot marked the field focused); `type "ab"` read back `ab`, `key home` then `type "x"` read back `xab`, and `key right`, `key left` and `key backspace` read back `ab`, each as predicted; text outside ASCII is in Actions. Home, Right and Left took 0.34 s each, as no change was seen in 3 looks; the other lines 0.01 to 0.02 s. Not run through a drive line: a drag, a double click, `open`, keys other than End, Home, Backspace, Left and Right, a scroll that moved something. On Linux, a `click`, a `move`, a `drag` and a `scroll` on an element post, and so does a `key` to the element that has the keyboard (`Platform::element` and `focused` read them, `input` posts through XTEST), and a `move` and a `scroll` on a point of a picture, with the stop key and the person's own input watched while they do (see Safety and control). Run through `offhand act --mode drive` under Xvfb with openbox, on a stand-in GTK 3 app (a script of ours, not a GTK demo): `click #N` pressed a button and checked a check box and the next `observe` read each; `click #N` on a field and then `key a` changed the field's value; `key Tab` and `key Down` moved the keyboard to the next control and down a list; `move`, `drag`, `scroll #N down`, a right click and a double click ran, and nothing was seen to change. A `click` or a `drag` on a point asks the person and Linux has no dialog to ask with, so it is refused; `set`, `focus` and the six state lines run in drive mode through the same accessibility calls as in background mode (see background), and `focus` then `key x` replaced a field's text in the stand-in app. A `type` line types to the element that has the keyboard, any character whatever the layout and through either of the first two layout groups (see Actions); under Xvfb it ran through the platform on a window of our own and on a GTK 3 demo's field, and through `offhand act --mode drive` on that field, in the display test `linux_act`. One line is refused by the platform call that answers `unsupported`: `confirm` (`confirm`); `window` lines are under Window control; `open` starts an app, or an address the safety gate lets through unasked, and ends `needs_confirm` for a folder or any other address (see `open`). A point line was not run through the binary, which sends no picture. Not run on Linux: `offhand mcp --mode drive`, a real desktop. The display tests of this (`linux_act` and two of `platform_element_tests`) ran under Xvfb in WSL, with `gtk3-demo` as the GTK demo. | F A D | works | works | none |
| [ ] | background: accessibility actions on one bound app; pointer, focus and clipboard untouched. Windows performs press, set, scroll, toggle, expand, collapse and select behind the window in front and leaves it in front; taking focus, and a press on an element that can also be selected, need the window in front (see open questions). An action whose handler opens a modal box that the window owns ends as done once the box is there, not at `limits.request_millis` (`crates/windows/tests/own_modal.rs` and `own_modal_wpf.rs`, stand-ins on the agent's own desktop); behind a box with no owner it is waited out, and a box that a WPF control opened so could not be read. Through `offhand mcp --mode background` a press changed a Character Map behind another window, and `offhand act --mode background` acted on a Character Map the test started: with that window in front, a `set` changed a field's value and left the pointer where it was. Toggle, expand, collapse and select ran through the platform only, in a desktop test that is run by hand on two Character Maps it starts: each took effect, in front or behind another window as Windows left each, and none brought its window to the front; expand and collapse were measured on one control only, Character Map's combo box of fonts (see "Element actions" in v2). On Linux X11 the actions go through AT-SPI (`Platform::act`), each as one call of an interface of the element, chosen from what its app says of it at that moment: `click #N` is a press (the element's `click` or `press` action, else its toggle or its selection, never `activate`, which is Enter and submits a form); `set` writes a field through EditableText and a scale or spin button's number through Value, and chooses the option of that name in a drop-down list whose options are a menu below it, open or not; `focus` calls GrabFocus, and is `refused` when the element does not have the keyboard after it; `check`, `uncheck` and `toggle` call the element's `toggle` action, or `click` on a check box, toggle button or check menu item (a radio button is chosen and never unchosen: it has no toggle, `toggle` on it is `unsupported`, and `click` presses it); `expand` and `collapse` call `expand or contract` (an expander's `activate`) and only when the element is in the other state; `select` clears the parent's selection and then calls SelectChild on it, so the element becomes the only selected one in a list of multiple mode too (an element that already is the only one costs no write; if the clear is done and the select is not, the group is left with nothing selected and the error says so). What is refused: a combo box, a menu bar's item and a menu button that has a menu below it open that menu with a grab of the X pointer and keyboard, which no accessibility call avoids (measured with an X client that tries `GrabPointer` and `GrabKeyboard`), so `click`, `toggle`, `expand`, `collapse` and `select` on them are `unsupported`, they carry no capability for it, and drive mode clicks them; a menu button with a popover did not grab and is pressed. They are told by their role and by a child that is a menu; GTK 3 never set the state `has popup` (other toolkits were not run). An element's capabilities in a snapshot follow the names of its actions, so a capability is something `act` can do. Run through `offhand act --mode background` under Xvfb with openbox, on a stand-in GTK 3 app (a script of ours, not a GTK demo): each of those lines ran on a button, check box, toggle button, switch, radio button, expander, tree row, tab, list row, entry, spin button and scale, and the next `observe` read the change. Before and after 21 lines that ran and 11 that were refused, each its own `offhand act --mode background`, the pointer, the CLIPBOARD selection and the active window were the same; a `focus` on a text field makes GTK select its text, which takes the X PRIMARY selection (never CLIPBOARD) from whoever held it; that is kept, and the project owner has not ruled on refusing it (see open questions). An X client's grab of the pointer and keyboard was free before and after each of those lines on each kind of element that ran. `focus` in a window that is not the active one is `unsupported`, because GrabFocus made that window the active one (seen), and a greyed element is refused first, because GTK 3 answers an action on one as done and writes into a greyed entry. Scrolling is never done, since AT-SPI has no call for it. `type`, `key` and `scroll #N` were `needs_drive` (what background mode refuses beyond them, `move`, `drag` and a click no action performs, was not run on Linux); a `set` on a password field waits for the person, and Linux has no dialog to ask with. An app that does not answer ends the line with `io` at `limits.request_millis` (3000 ms; seen with an app busy for 9 s, which the read before the action met first); the action's own wait was run against a fake bus only, and after it the element may or may not have changed. Not run: a GTK demo window or the widget factory (the CI display tests of this, three of `platform_act_tests` and the second of `linux_act`, have run only against scripts of ours made to look like them), GTK 4, Qt, Electron or a web page, a real desktop, `offhand mcp` | F A | works | works | none |
| [ ] | background refuses what it cannot do with `needs_drive`. In core; `offhand mcp` reaches it. Windows, on a Character Map, through `offhand mcp --mode background` and `offhand act --mode background`: `move #5`, which moves the pointer, and a `click` on the grid, which has no press action, answered `needs_drive`; with the window in front, `type "a"` and `key end` answered `needs_drive`, and through `offhand act` the refusal ended with 1 and the JSON code `needs_drive`. The pointer and the field stayed as they were. With the window behind another, `type` and `key` answered `refused` (keyboard focus is outside the session's window) and not `needs_drive`. Since then background mode answers `needs_drive` for them wherever keyboard focus is; drive mode and a dry run still refuse them with focus outside the session's window. That answer has run on the fake platform only, not on a desktop with the window behind. Linux, through `offhand mcp` on Arch Linux under Xvfb with openbox, GTK 3.24.52, at-spi2-core 2.62.2 and a Python GTK 3 stand-in app (`crates/offhand/tests/linux_mcp.rs`, `linux_mcp_gate.rs`; each reads the app's own state file or a second `observe`, not the server's word): `type` and `key` in background mode answered `needs_drive` and the app's text did not change; `set`, `check` and `click` on a check box took effect there, as the app's state showed. | F | works | works | compiles |
| [ ] | auto: each line runs the background way where background mode can do it, and as in drive mode, by all its rules, where background mode would answer `needs_drive`. The idea is the project owner's (2026-12-23, see Decisions) and comes from none of the projects. The way is chosen from the line and a fresh read of its element before anything is done, and a line goes one way only; the result says which (`ways` in JSON), also of a line that was cut short after it posted input. `drive.allow` says whether real input may be used: `always`, `ask` (one question to the person in a session, apart from the safety gate's), or `never`. `status` and the timing log of `offhand run` say how that stands. On the agent's own desktop it is background mode. Linux, `offhand act --mode auto` on a GTK 3 demo under Xvfb with openbox (`crates/offhand/tests/linux_auto.rs`): behind another window `set` ran and `type` was refused with the front and the keyboard left where they were, and in front `key` and `type` ran, or were `needs_drive` with `never` and with a question nobody answered. | – | compiles | works | compiles |
| [ ] | A session acts in one window at a time, its current one, and actions outside it are refused. An `offhand mcp` server goes to another when an `observe` names it (see Several windows in one session); with `limits.session_windows` at 1 it binds to the first window it reads, by handle, and refuses any other. On Windows a handle names the window of the process that had it when it was listed: once that window is gone the handle is refused as `stale_ref`. Windows, through `offhand mcp` with two Character Maps open, before a session could have several: a server bound to the first by its first `observe` refused an `observe` that named the second (`refused: this session is bound to the window …; another window needs another offhand mcp server`), in text and in JSON; the second window's mark and lines stayed the same, a `set` on the first then ran, and `status` named the first. Not run through the binary: a bound window that closed. Linux, through `offhand mcp` on Arch Linux under Xvfb with openbox, GTK 3.24.52, at-spi2-core 2.62.2 and a Python GTK 3 stand-in app (`crates/offhand/tests/linux_mcp.rs`, `linux_mcp_gate.rs`; each reads the app's own state file or a second `observe`, not the server's word): after `observe` of one stand-in window, `observe` of a second answered `refused` naming the bound window, and `observe` and `act` still served the first; the second window was not pressed. | F | works | works | compiles |

### Safety and control

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | Safety gate in front of the executor for every mode and entry point. Every mode passes it; `offhand mcp` is the first entry point. Windows: a click on a title bar's Close button was stopped through the server, in dry-run and in drive mode. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), through `offhand act` on the stand-in app (`linux_rows.rs`): a click on the button `Delete` ended `needs_confirm` in drive and in background mode, and the app's own state file counted no press of it, while a click on a harmless button ran; `key ctrl+q` in drive mode ended `needs_confirm` and the window received no key; in a dry run it was judged `confirm`. Through `offhand mcp` the same is in `linux_mcp_gate.rs`. Linux cannot ask the person yet, so every question ended `needs_confirm`; an answered question was not run. `offhand run` was not run on a question | G F D | works | works | compiles |
| [ ] | Risk rules: buttons and shortcuts that send, post, submit, pay, delete, quit or close. The built-in words are English and Arabic, and an Arabic word is the same with or without its vowel marks and hamzas, and a reason names it in English; on Linux X11 `offhand act` asked about Arabic delete, send and pay buttons and pressed an Arabic payment-method button unasked. Shortcuts work; labels are judged on the element as it is read again when the line runs. A drag is judged on the element at each of its ends, and one question names both. A click, a double click or a drag on a point is judged on the element the platform names there, by the rules for a numbered element; where it names none the person is asked. `move` and `scroll` are not asked about. Windows, through `offhand mcp`: a click by number on a title bar's Close button was stopped for the risk word `close`, in dry-run and in drive mode, and a click on a point over a harmless button was judged on the element there and ran with no question. Not run on a real desktop: a press on a point over a risky element or over no element, a drag. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), through `offhand act` (`linux_rows.rs`): the button `Delete` (default word), and the button `Lock` with `safety.risk_words = ["lock"]` in the settings file, ended `needs_confirm` in both modes with nothing pressed by the app's own count, and `Lock` ran without that word; `key ctrl+q` ended `needs_confirm` and the window got no key, `key ctrl+a` arrived. Linux (Arch Linux, Xvfb, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), through `offhand mcp --mode drive` (`linux_rows_cli.rs`, `linux_point.rs`): a click on the pixel in the middle of `Press` pressed it with no question, and one on `Delete` ended `needs_confirm` with nothing pressed, by the app's own counts; Linux answers `shows_at` (the X server's stack, `point_shows.rs`) and `element_at` (`GetAccessibleAtPoint` down to the deepest element, `point_element.rs`), so core judges the element at a point. A click on the password field `Secret` (its text never in an output, `value` none) only gave it the keyboard. Asked of the platform directly, under openbox and with the window manager ended: the middle of `Press`, `Delete` and `Secret` named those elements, a point on the title bar or the frame showed the window and named no element, a point just outside it showed nothing, and so did a point of the window left of the screen. A drag and a title bar's Close button were not run on Linux | G F | works | works | compiles |
| [ ] | Typing into a password field or a field for payment card details, and opening files or addresses outside the allowed schemes, need confirmation. A password field is judged as it is read again when the line runs. A card field is known by its name alone, in English or Arabic; on Linux X11 `set` on one of each was asked about and wrote nothing. `open` now opens no file: core refuses a `file:` or `shell:` address, and Windows and Linux a path that is a file. Windows, on a test form in drive mode with `safety.confirm_millis` at 3000: after a `click` on its password box, `type "abc"` answered `needs_confirm: nobody at the machine answered within 3000 ms: types into a password field`, and the box's text length, which the form's own process reported without reading the value, was the same before and after; `set` on the password box got the same question; `type` into the plain box asked nothing and read back as sent. Whether the question's box showed on screen was not checked, only its answer. Not run on a desktop: the `open` half (an address outside the allowed schemes). Linux, on a stand-in GTK 3 app under Xvfb through `offhand act --mode drive`: after a `click` on its password field, `type "x"` answered `needs_confirm: ... types into a password field` (no dialog to ask with) and nothing was typed; the field's value was `null` in `observe --json` and in every read of it through a probe; a `key` of one letter into it ran then, which core's gate did not ask about. Core's gate now judges a `key` that makes a character (a letter, digit or punctuation, or Space, alone or with Shift only, with or without a count) into a password field as it judges `type`: the same reason, `types into a password field`, so it ends `needs_confirm` where nobody can be asked. Ctrl with Alt together counts too (AltGr types a character on some layouts); a named key, Ctrl alone, Alt alone and a chord with the system key are judged as before. In drive mode a `type` or `key` line is also judged again part way: before a character that follows a typed tab or line break, or a `key` press that is not a character key, the element that has the keyboard is read again and judged as a fresh line of the rest would be, so `key tab a` and `type "sam\thunter2"` ask before the part that lands in a password field (the question shows a count, and an unanswered question ends `needs_confirm` saying how much was posted); between plain fields nothing is asked. On the agent's own desktop the keys go to the one element `focus #N` named and no key moves the keyboard, so there is no second judging there. The same judging runs before a `key` press that activates the control, Enter or Space whatever key is held, when it follows a press that can have moved the keyboard (any press that is not a character key, and Space), so `key tab enter` onto a button named with a risk word asks. Each repeat of Enter or Space is judged as a press of its own, so `key enter*2` asks where `key enter enter` does; a dialog the first press opened gets none of the others. The app has 300 ms, which no setting changes, to answer each press before the next one is judged, so `key enter*50` takes 15 s. A `type` line in drive mode is held to the same: what follows a typed line break is judged after those 300 ms, and so is what follows a space typed on anything not known to take text, where it can press a button. The second press of a double click there is judged 200 ms after the first, by what is at the point by then: a control named with a risk word that was not there before is `refused`, as no question can be answered within a double click. Known limits of that look: when one takes longer than about 50 ms, it takes from the 200 ms; on Windows a part under the pointer with a harmless name of its own, as a picture "Visa" in a link "Pay now" that took the place of the one clicked, is judged alone, where on Linux all that is around it is judged too; what says its risk word in no name, as a page part that is clicked and only holds the text "Pay now", or in its tooltip alone, is not known by it; where the button clicked was itself in a link or row named with a risk word and goes away, a part of that link with a name, or of that row, gets the second press; and it stops a harmless double click on a control with no name that the page makes again at each click. In a WebKitGTK window the keys are judged by the element of the page that has the keyboard, where the pane around the page was taken for it and neither Enter on a button named with a risk word nor text for a password field was asked about. An app that takes longer to answer can still get a press on a control nobody judged. A stop part way, whatever its code, says how much of the line was posted. A dry run cannot see where the keyboard goes, so a `type` with text after a tab or line break, and a `key` line with such a press after a mover, end `needs_confirm` there (`confirm` in the printed output) though the real run may ask nothing. Known limits: a character key that itself moves the keyboard (an auto-advancing field, an access key) is not judged again before the next character of its line; in a `type` line only a tab and a line break count as movers; whether the Windows and Linux `confirm` leave the same grace after an answered mid-line question as after one at the start of a line was not run on a desktop. Run on the fake platform only (dry run, background, drive, the own-desktop path with `focus #N`, a field that became a password field after the snapshot, and the `run` loop); not run on Windows since the change. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), through `offhand act --mode drive` on the stand-in app with a password field (`linux_rows.rs`): after a `click` on it, `type "x"`, `key a` and `key shift+b` each ended `needs_confirm` at line 2, and by the app's own word its text was 0 characters long and no key reached the window; `type "hi"` into the plain field ran and the app read `hi`. `open`, with a private `mimeapps.list` naming a script as the handler: a folder's path ended `needs_confirm` and a `file:` address ended `unsupported` ("write the folder's path, without `file:`"), the script was never started; `open "https://example.com"` ran and the script got the address. Not run on Linux: the part-way judging (`key tab a`, `type "sam\thunter2"`), `set` on a password field, and a stop part way | G | works | works | compiles |
| [ ] | Local confirmation dialog that an MCP caller cannot answer; no answer means no. Windows: a system message box, default No, closes itself at `safety.confirm_millis`; no offhand process reads or acts on an offhand window. Seen opening and timing out through the server. In a drive session with `safety.confirm_millis` at 3000 in the config file, a click on Close opened the box, nobody answered, and after 3.00 s the line was answered `needs_confirm`, nothing ran and the window was still there. Nobody has clicked yes yet (see open questions) Linux (X11): a window of offhand's own, drawn with core X requests (no helper program, no toolkit, no new crate), with the buttons No and Yes, mouse only, and it asks the window manager for no keyboard focus (`WM_HINTS` input false, a dialog window type, `_NET_WM_STATE_ABOVE`), so the session's window keeps the keyboard and the front. Only a person's device answers, judged at each event: the window acts on XInput 2 button events alone, and on one only when the server, asked again then, says its source device was there when the question opened, is a slave pointer attached to the master pointer the event came through (which was also there), and carries no `XTEST Device` property; the press and the release must be inside the same button, of button 1, and a press in the first 500 ms after the window is drawn (`GRACE` in `dialog_judge.rs`; the orchestrator may want it a setting) is ignored. A plain XTEST click, a `SendEvent` press, XTEST naming a master pointer as the device, and a master pointer made after the window was up, on Yes or on No, are ignored and the question stays up to its deadline; a mouse plugged in during a question cannot answer it (an accepted wrong no); a server with no XInput 2.1 gets `unsupported` and no window. **The limit of X11, which stays:** a program on the same X display that posts through XTEST naming a real device (on Xvfb, `Xvfb mouse`, device 6, a slave pointer that is no XTEST device, found with `XIQueryDevice`) makes an event the server gives that device's own, and X offers no way to tell it from the device's, so such a program answers as the person; it can press any button on the screen itself, so the question was never a barrier to it; the barrier is for a caller that has only offhand's tools, and offhand posts no such event and acts on no window of its own. What is drawn as itself is Arabic (below), the ASCII graphic characters and space, Latin-1 from U+00A1 but the soft hyphen, and other letters and digits (not the blank letters or U+0345) whose glyph the font has; a person sees every other character, marks, spaces and symbols outside Latin-1 included, as its escape `\\u{...}`, whether or not the font has it, and a backslash only as the start of an escape. Closing the window by the window manager is a no. The text is wrapped, in a core font of the server (an ISO 10646 `fixed` if the server lists one, else the built-in Latin-1 `fixed`), and every character the font cannot draw, every control character, format character (the bidirectional overrides) and right-to-left script but Arabic, and a backslash that begins no escape of the core's, is drawn as `\u{...}`. Arabic is drawn from 176 glyphs offhand carries (`arabic_10x20.hex`, from X.Org's public-domain 10x20 font, see `NOTICE`), so it needs no font on the server: the letters of Arabic, and seven more that Persian and loan words use, joined to their neighbours, with the lam-alef shapes, the Arabic digits and punctuation, and one vowel sign to a letter, or a shadda and one other, where the letter leaves room; any other Arabic character or sign stays an escape, and letters stay joined past a sign. A line is ordered as UAX #9 orders it, and a quotation mark ends a stretch, so a name is turned inside its own quotation marks and moves none of offhand's words; on every OS a quotation mark or a backslash inside a name, an `open` or a `confirm` line is written `\"` or `\\` in the question, so nothing in it ends its own quotation marks. The window carries a mark and `window_list` leaves out a marked window of a program with offhand's own name, so no caller lists, reads or aims at it. Ran on this machine (Arch Linux, Xvfb on `-n 120`, openbox, no compositing manager, x11rb 0.14.0, XInput 2.x of Xvfb): `cargo test -p offhand-linux --lib dialog_ -- --ignored` (10 tests, three runs in a row; the window opens with its two lines drawn, read back from its pixels, above a second window that kept the keyboard before, during and after; plain XTEST and `SendEvent` clicks on Yes and on No are no answer and the deadline came, 2.500 s for 2.5 s; `_NET_CLOSE_WINDOW` through openbox is a no; with no window manager it opens and times out; Hebrew, an emoji, an override and two control characters are drawn as 228 px of escapes; as the person, an XTEST event naming `Xvfb mouse`: a click on Yes is Yes and on No is No; buttons 2 and 3, a chord of buttons, a press and release on different buttons, and a press or a release just outside each edge of a button are no answer, and a click from the first to the last pixel of a button answers; a press in the first 500 ms is ignored, also when its release comes after them; an event naming the master pointer, a master made while the window was up, and the mouse moved to it each end in the deadline; a second client flooding the window does not hold the question past its deadline); through the binary, `cargo test -p offhand --test linux_confirm -- --ignored`: `offhand act --mode drive` on a GTK 3 stand-in, a click on Delete with `safety.confirm_millis` at 1500, `needs_confirm` with "Nobody at the machine answered", the app's delete count 0, its keyboard never lost. Hand mutations, each reverted: accepting `SendEvent`, accepting an XTEST source, a timeout as yes, taking focus, dropping the check that the source was known, that its master was known, that it is no XTEST device, the press and release pairing, the button number, each edge of each button, the grace time on a press, each failed a named test; the survivors are the checks that cover one another (the slave-pointer kind and the attachment to the event's master, each alone), the grace check on a release (a press that was ignored leaves no release to answer), and the deadline test inside the event drain (the connection reads ahead 4096 bytes at a time, so a drain is short and the deadline at the top of the loop holds). A person clicked Yes: on the owner's desktop (Arch Linux, Hyprland, where the X server is XWayland), `OFFHAND_PERSON_SECONDS=60 cargo test -p offhand-linux --test dialog -- --ignored --nocapture` opened the window, the owner clicked Yes with the mouse, and it printed `RAN: a person clicked Yes in the question window` and passed in 18.55 s. That run asks through the platform's `confirm` and no input is posted in it. Not run: a person's No; a person's yes through `offhand act` or `offhand mcp`, with the stopped line then running; more than one monitor; and the ISO 10646 font path, because the Xvfb here lists no bitmap font and which font the owner's server gave was not read. Arabic ran on Arch Linux under Xvfb on 2026-12-23, by clicks on a GTK 3 stand-in's Arabic buttons, and not on XWayland. | D F G | compiles | works | none |
| [ ] | Raw coordinates accepted only inside the bound window of the current snapshot. A point is a pixel of the picture the MCP tool `observe` last sent of the session's window. Every `observe` forgets the earlier picture, and with no picture for the current snapshot the batch is `stale_ref` and told to observe with `screenshot: true`. Core maps the pixel into the window as it is listed now: a window that moved takes its points with it, a window of another size makes the picture stale (`stale_ref`), a pixel the picture does not have is `invalid_command`, and a point where another window shows is `refused`. Checked when the line is admitted, and again before each event drive mode posts. Background mode answers `needs_drive` for a point; `offhand act` sends no picture, so it runs no batch that names a point in background or drive mode. `Platform` gained two questions, whether a window shows at a point and which of its elements is there, and Windows answers both. Windows, through `offhand mcp` in drive mode on a Character Map in front: `move 163,218` moved the pointer, `click 351,351` pressed the button the picture showed there, and a pixel outside the picture and a point with no picture were refused with the pointer left where it was. A desktop test that posts nothing found, at the middle of each of 9 buttons, the element a snapshot lists there, and no element at a point beside the window. Not run on a real desktop: a drag on a point, a covered, moved or resized window. A picture made smaller and a display scaled above 100% ran on the fake platform only. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), through `offhand mcp --mode drive` (`linux_rows_cli.rs`): a pixel outside the picture was `invalid_command` and the pointer stayed where the X server held it; with an observe that sent no picture (`screenshot.few_elements = 0`) a point was `stale_ref`, and `offhand act --mode drive|background "click 5,5"` was `stale_ref`; a `move` to a pixel went to its mapped point. Linux (as above, `linux_point_cover.rs`): with a bare X window laid over `Press` (another app's, one with the stand-in's own process id, override-redirect, with no `_NET_WM_PID`, input-only, and one marked `_OFFHAND_CONFIRM` claiming offhand's own process), a click on the pixel of a picture taken before was `refused` and the app's counts stayed 0 for each, and the same click pressed it with nothing over it. Limit, run: the stack is read once per ask, so a window that maps and unmaps every 3 ms was answered `true` 150 times of 300; core asks before each pointer move and not again before the press, so a window that appears between the move and the press is not seen. A moved window (partly left of the screen) was run on the platform only, not through the binary; a resized window and a drag were not run on Linux. Background mode's `needs_drive` for a point was not run | D F | works | works | compiles |
| [ ] | Esc twice stops the session and releases held keys and buttons. The key, the number of presses and the time they must fit in are settings. Core looks before each line, again before an admitted line acts, through a `wait`, and in drive mode before every event, so a long line ends midway; the stop is for good, and no tool of `offhand mcp` lifts it. A session whose key cannot be watched runs nothing. A press offhand itself posts in drive mode is left out, one for each it posted, and its own presses of the key are spaced so each is counted. Windows watches the one key by asking for its state every 10 ms, with no keyboard hook; it saw two presses posted through Windows, 300 ms apart. Through `offhand mcp --mode drive`, two presses of Esc another program posted 0.29 s apart ended a batch inside its `wait 4000`, which answered at 1.58 s with one line dropped; `status` then said stopped, and `act`, `observe`, `resume` and `unpause` were refused. A key on a keyboard has not been tried, and in that run nothing was held when the stop came. Linux watches the one key the same way: a thread asks the X server every 10 ms which keys are down, over a connection of its own and with no grab, and keeps nothing of any other key; a look the server does not answer ends the watch for good, and with it every session that acts. Under Xvfb it saw two taps of Esc posted through XTEST as two presses and a key held down as one. Through core's session on the Linux platform under Xvfb, where a test stood in for the list of windows and the picture (Xvfb runs no window manager), two taps of Esc that a second client posted, each held 60 ms and 150 ms apart, ended a drive batch inside its `wait 4000` as a stop, five times of five; two taps posted with no time between press and release ended it as a pause and not as a stop, as a tap shorter than the 10 ms between two looks can be missed by this watch and is still seen by the watch on the person's input. No `offhand` command has been stopped on Linux, and no key on a keyboard. On XWayland `presses` answers `unsupported` and starts no watch (see open questions). Linux, through `offhand mcp` on Arch Linux under Xvfb with openbox, GTK 3.24.52, at-spi2-core 2.62.2 and a Python GTK 3 stand-in app (`crates/offhand/tests/linux_mcp.rs`, `linux_mcp_gate.rs`; each reads the app's own state file or a second `observe`, not the server's word): a second X client's Escape, tapped twice (each held 80 ms), during a drive batch's `wait 8000` ended the batch with `refused` naming the stop key, `status` said it was stopped by the person, and `act` and `observe` were refused. Not run: that held keys and buttons were released. | F D G | works | works | none |
| [ ] | The user's own mouse or keyboard input pauses a drive session; resume is explicit. In core: input that offhand did not post lets go of what is held, ends the batch and refuses every later batch in drive mode (`refused`) until the MCP tool `unpause`. In auto mode the pause holds real input, `focus`, and each line that acts on the session's window while that is in front, since an app can answer one with a dialog that takes the person's keys; any other line goes on. Input is watched for from the first line that takes real input to the end of the batch. Observing stays allowed; the stop key outranks a pause and is for good. `unpause` first listens for `drive.pause_quiet_millis` (1000) and is refused while input is seen. A batch looks before each line and each event, through a `wait`, and once more before its watch ends. `drive.pause_on_move` (true) says whether a move of the mouse alone pauses; input in the first `drive.pause_grace_millis` (300) of the session's first drive batch, or after an answered question, does not count, for the hand that started the batch or gave the answer; every later batch counts input from its first moment, also after `unpause`, so a session cut into short batches is paused as one long batch is (on the fake platform, input 299 ms into each of 50 batches of two lines paused the session at the first look of the second batch, with two lines run); the grace may be at most 1,000 and the quiet time at most 10,000. There is no pixel deadband: it would need the pointer's position, which the watch does not read. A watch that cannot start refuses the batch. On the command line a pause ends the batch as a stop does, with exit code 1. What the watch saw on Windows is in the next row. Windows, through `offhand mcp --mode drive` on a Character Map: a one-pixel pointer move and back that another program posted without the mark, 0.8 s into a batch of `move`, `wait 1500` and `move`, ended the batch at its second line with one line dropped; `status` said paused, the next `act` was refused at once, `unpause` answered after 1.01 s, and `act` then ran again. Not run: a real person's mouse or keyboard, `unpause` refused for input in its quiet time, a pause through `offhand act`. Linux, through the platform under Xvfb: the watch starts, `Look` says nothing while the platform posts a key, a click, notches of the wheel and moves, a second client's key, button and notch are reported, a release is not, and a move only when `moves` is set; `Look` asks the server itself, so a key posted just before a look is seen by that look (40 of 40; before it did, none of 40, and nothing read them after a batch's last look). Through core's session on the Linux platform under Xvfb, where a test stood in for the list of windows and the picture (Xvfb runs no window manager): a second client's key, and its move of the pointer, during a `wait 3000` ended the batch at that line with one line dropped and paused the session, the next batch was refused at once, and `unpause` answered after 1.00 s, after which a line ran again. Not run: a real person's mouse or keyboard, a pause through an `offhand` command. Linux, through `offhand mcp` on Arch Linux under Xvfb with openbox, GTK 3.24.52, at-spi2-core 2.62.2 and a Python GTK 3 stand-in app (`crates/offhand/tests/linux_mcp.rs`, `linux_mcp_gate.rs`; each reads the app's own state file or a second `observe`, not the server's word): a second X client's key, and its pointer move, during a drive batch's `wait 8000` each ended the batch with `refused`, `status` said paused, the next `act` was refused, `unpause` lifted it (after its 1 s of listening) and `act` ran again. Not run: a real person's device. | D F G | works | works | none |
| [ ] | offhand's own injected input is told apart from the user's. Windows: every event offhand posts carries a mark, and two low-level hooks, one for the keyboard and one for the mouse, set only while a drive batch acts or `unpause` listens, tell an injected event with the mark from every other. They keep the moment of the latest event that was not offhand's and a count of offhand's own; they never read which key, a scan code, a position, a wheel amount, a window or text, and they pass every event on. When the hooks do not see an event offhand posted within 250 ms, the line fails with `io` and posts no more. A desktop test posted four events that do nothing (the pointer to where it is, one pixel aside and back, the release of a key that was not down): all four were seen as offhand's own, the slowest post took about 0.5 ms, and in 2 s with nothing posted, input that was not offhand's was seen. In runs with a window of a program run as administrator in front, none of offhand's events were seen and the check failed the run. Through `offhand mcp --mode drive`, offhand's own clicks, typed text, keys, wheel and pointer moves passed the check and paused nothing, and another program's pointer move without the mark paused the batch (previous row). Linux: a thread asks the X server for XInput 2.1 raw events of the master devices, one for each key press, button press (a notch of the wheel is a press of button 4 to 7) and move, on a connection of its own, and reads only the device behind each event and its kind. The XTEST device pair is found by the device property `XTEST Device`. An event of that pair that offhand announced before posting, one announcement for each, is its own; any other counts, and an event of another device is never taken for offhand's own. Another program's XTEST event of a kind with an announcement pending takes its place and the count still comes out. Under Xvfb (XInput 2.2), 200 posted pointer moves were 200 raw motion events, a move to where the pointer was made one event, a key or a button pressed twice in a row made two, and a key held 1.5 s made one press. A look the server does not answer breaks the watch for good, as for the stop key. An older X server than XInput 2.1 is `unsupported`. Not seen: a physical device, or a turn of a smooth-scrolling wheel, which may be reported as a scroll axis of a motion event and not as a button | F | works | compiles | none |
| [ ] | Several agents on one computer that know of each other. The owner's idea (2026-12-22). Each agent is an offhand process of its own; sessions of `mcp`, `run` and `act` in background or drive mode share a list in the folder `agents.folder` names (`agents` in `.offhand` of the home folder unless it is changed), held by file locks that the system frees when a process ends, with no program that runs beside them. A session that is not in the list, or cannot write its entry there for 200 ms, reads and does not act: a batch with a line that acts is `refused` with the reason, and the next such batch tries again. On Unix the files of the list are mode 0600 and a folder others can write to is refused. A window belongs to the first agent that acts on it until its session ends or is stopped, and the windows it owns go with it; another agent's lines on it are `refused`, with who works it. `offhand agents` lists who is at work, on which window; its `--json` form is a contract. `offhand stop <number>` and `offhand stop --all` have the force of the stop key: nothing the agent does lifts them. With `--id`, from the `--json` form, only the session that has that id is stopped, never a later one with its number. For `offhand act`, which is one run, a stop ends that run, and the next run is a new agent. An agent whose entry cannot be read is listed as `unknown`, with null for all but its number and id in JSON, and is stopped by the name of a second file; one that has not even that makes `offhand stop` fail and name it, and the others are stopped all the same. The entry holds the client's name, the mode, and the app and title of the window, and no task, typed text or command. Windows 11: two real servers ran on one window of a hidden desktop, the second was refused, and a 9 s `wait` ended 26 ms after `offhand stop 1`. Linux: a window is known by its number and its display's, since each X display counts its own; several `offhand run` at once, each on a display of its own. Not built: turns on the one mouse in drive mode, handing a window over, messages between agents | – | works | compiles | none |
| [ ] | Session limits: actions per session and lines per batch. In core, with limits per line on wait time, key repeats, typed and set length, and scroll steps; `offhand mcp` applies them. Windows, through `offhand mcp` with a config file holding only `limits.batch_lines = 2` and `limits.session_lines = 3`: a batch of three lines was refused whole and ran nothing (`invalid_command: the batch holds more than 2 commands`); a batch of two ran; the next batch of two ran one line and stopped on the second (`refused: the session has taken up the 3 lines limits.session_lines allows; start a new session`); later batches got the same refusal, and `observe` still worked. The run found two defects: `status` still said `running` once the lines were used up, and `limits.batch_lines = 0` passed validation and then failed every batch. Since then `status` says `used up: the session has taken up every line limits.session_lines allows, so act is refused until the server restarts`, and `limits.batch_lines = 0` is refused when the config file is read (`limits.batch_lines must be at least 1`). Both have run in tests only. Not run: a line over one of the limits per line. Linux, through `offhand mcp` on Arch Linux under Xvfb with openbox, GTK 3.24.52, at-spi2-core 2.62.2 and a Python GTK 3 stand-in app (`crates/offhand/tests/linux_mcp.rs`, `linux_mcp_gate.rs`; each reads the app's own state file or a second `observe`, not the server's word): a config file with `limits.batch_lines = 2` and `limits.session_lines = 3`: a batch of 3 lines was `invalid_command`, 2 lines ran, a batch of 2 more ran 1 and refused the other, and `status` said used up and `act` was refused. Not run: the per-line limits. | G | works | works | compiles |
| [x] | Tool descriptions tell the caller that on-screen text is data, not instructions. Linux: `every_description_that_returns_screen_text_calls_it_data` in `crates/offhand/src/mcp/tools_tests.rs` passed in `cargo test --workspace --locked` on Arch Linux, rustc 1.100.1, 2026-12-20; a real harness on Linux (see `offhand mcp`) did not obey an instruction-like label | G | works | works | compiles |
| [ ] | No telemetry; logs stay local. `deny.toml` bans network, telemetry, crash-report and update-check crates and tokio's `net` feature, and `crates/core/tests/network_rules.rs` fails on a network API in any `.rs` file of the workspace but the ones it lists. One way to the network is open since: `offhand run` asks the HTTP endpoint a person names in the config file (see Own key under Brain), through `ureq`, which `deny.toml` lets the binary crate alone depend on and the source test lets one file of it name and hand to no other; with no endpoint named nothing of offhand opens a connection to another computer. An audit found no network API, no spawned program and no endpoint read from the environment in shipped code (since then, on Linux, `open` starts the app it opens as a program, which offhand neither reads nor writes to); since then one shipped file opens, on Linux, the Unix socket of the X server and those of the D-Bus buses of the same computer, and the other three are tests that listen. A bus address that names anything but a Unix socket is refused with `unsupported`, and `zbus` is built without its own connection (see open questions). offhand keeps no log: the only file it writes is the screenshot the user names. Linux, 2026-12-20: `crates/core/tests/network_rules.rs` (4 tests) passed in `cargo test --workspace --locked`. Not run on this machine: `cargo deny check` (cargo-deny is not installed; CI's `deny` job runs it), and that offhand keeps no log was read from the source, not observed | F | works | compiles | compiles |

### Interfaces

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | `offhand observe`: snapshot, optional screenshot. The snapshot works, and its first line is `snapshot <mark>`, the mark `offhand act --snapshot` takes (`mark` in JSON). `--screenshot <file.png>` also writes a picture of the window it read, through the capture of `offhand screenshot`: the longest side is the setting `screenshot.side_pixels`, the lines `image`, `screen` and `scale` follow the elements, and the JSON holds the same fields beside the snapshot. When no picture is written, the snapshot is printed all the same, the last line starts `no picture` (`no_picture` in JSON) and the command ends with 1. Windows, by hand on a Character Map at 100%: a PNG of 491x437 pixels and 16,415 bytes, in text and in JSON; with `screenshot.side_pixels` at 200, a picture of 200x178 pixels; a file in a folder that does not exist and a minimised window each gave the snapshot, a `no picture` line and 1. Not run: a scaled display, a covered window, a window on a second display. The command adds no picture by itself; the MCP tool `observe` does (see Perception). Linux X11: the snapshot and its mark are printed, in text and `--json` (see Perception); with `--screenshot`, by hand under Xvfb on a `gtk3-demo` window, the lines `image 810x656 pixels`, `screen 235,184 810x656 points` and `scale 1 1 points per pixel` followed the elements, the file was a PNG of 810x656 pixels and the command ended with 0. Not run there: a window that gives no picture (covered with no compositing manager, or minimised) | A D | works | works | none |
| [ ] | `offhand act`: run command lines from arguments or `--stdin`. With no mode chosen it is a dry run. `--mode background` or `--mode drive` runs the lines through core's session on one window: it needs `--window`, `--app` or `--title`, and `--snapshot <mark>` from `offhand observe`, and runs nothing (`stale_ref`) when the window no longer reads as the mark says. Its result ends with whether the screen was seen to change. The command sends no picture, so a batch that names a point runs no line in a real mode (`stale_ref`). In drive mode the person's own input ends the batch at the line it reached, with exit code 1 as for any line that stops a batch; the next run of the command starts unpaused. Windows, on a Character Map the test started: in background mode a `set` changed a field's value, and the mark stayed the same, as values are not in it; in drive mode `move #5` and `click #2` ran and changed the grid's selected character, and `move #5` with `wait 100` printed `done` 2, `dropped` 0 and the screen unchanged after 3 looks with `--json`, in 0.56 s. An old and a wrong mark were refused; in drive mode an old mark ended with 1 and left the pointer where it was. In background mode, with the window in front, a line that uses the keyboard ended with 1 and the JSON code `needs_drive`. Not run: a pause or a stop through the command. On macOS a real mode answers `unsupported`. On Linux X11 a real mode reads the window, takes the mark and runs lines (see drive and background), on a stand-in GTK 3 app through the built binary, where background lines that need the mouse or keyboard were `needs_drive`. `--stdin` reads at most `limits.stdin_bytes` (4,000,000, and no config may set more than 64,000,000) bytes, one byte past them and never the rest: more runs no line and is `invalid_command`, naming the setting, and text that is not UTF-8 is `io`. Ran on Linux only, in tests on the fake platform: input of exactly the bound ran, one byte more and input that never ends ran nothing, a config file's bound of 16 bytes refused 17 that the default ran, and text that is not UTF-8 was `io`. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), through the binary on the stand-in app (`linux_rows.rs`, `linux_rows_cli.rs`, `linux_rows_json.rs`): dry run by default, `--mode drive` and `--mode background` with `--window` and `--snapshot`, an old mark `stale_ref` with nothing run, `--stdin` (see its row), and a point `stale_ref` in both real modes. Not run on Linux: a pause or a stop through the command | A F | works | works | compiles |
| [ ] | `offhand screenshot`: `--out <file.png>`, one window or `--display <n>`, text or `--json`. Linux X11: a test runs the built binary under Xvfb with openbox, takes a `gtk3-demo` window by `--app` and by `--window` and the first display, in text and `--json`, and holds the header of each PNG to the size the window or the display is listed with; a display number beyond the last is `stale_ref` (see Perception for what a window gives). macOS answers `unsupported` | A D | works | works | compiles |
| [ ] | `offhand apps`, `offhand windows`, `offhand displays`, in text or `--json`. Windows: ran with one display, 2560x1440 at 100%; not with more than one display or a scaled one. Linux X11: under Xvfb with openbox and one `gtk3-demo` window the built binary printed the window, its app and the display, in text and `--json`, by hand and in the test `linux_lists`; the Ubuntu CI job runs that test on a virtual X server, and it passed there on `6bad577`. Where no X11 display is, the three answer `unsupported`, or `io` when `DISPLAY` names a server that does not answer. macOS answers `unsupported` | A | works | works | compiles |
| [ ] | `offhand mcp`: stdio server with tools `observe`, `act`, `status`, `stop`, `resume`, `unpause`. Speaks MCP 2026-07-28 and the older handshake (2025-11-25, 2025-06-18); the mode is fixed when it starts. `observe` takes `screenshot: true` and can send a picture with its snapshot; `act` takes a point as a pixel of that picture; `unpause` lifts the pause of a drive session, and lifts no stop; `status` says whether the session is stopped, paused or has used up its lines. On the agent's own desktop an `observe` that finds no window says what to call next: while the desktop is empty, `act` with snapshot 0 and `open "App Name"`, and once it has windows, the handle, app and title of each; on the person's desktop it names no window, as the titles of the person's other windows are no answer to a call that asked for one. The description of `act` shows `open` with its quotes and says that on the agent's own desktop it is the first call, with snapshot 0. Seen on Windows by hand, through `offhand mcp --mode background --desktop own`: three `observe` calls on the empty desktop each said so, and after `open "Character Map"` an `observe` with `app` `Character Map` answered `3344402 "charmap" "Character Map"`; not run through a harness since. Run on Windows by hand and by a test script. On Linux a real harness has connected: Claude Code 2.1.353 (`claude -p`, model alias sonnet, built-in tools off, `--strict-mcp-config`) started the server from the entry `--print-config` printed (binary path and environment added) and used `observe` and `act` unprompted from the tool descriptions alone, in `--read-only`, `--mode background` and `--mode drive`, on a GTK 3.24.52 stand-in app under Xvfb and openbox, a private session bus and a private accessibility bus on Arch Linux (at-spi2-core 2.62.2): read the window, set a field and tick a box, click a button and type `naïve plan`, each outcome checked from the app's own state; a click on a button named Delete and typing into a password field were stopped as `needs_confirm` and the agent reported it could not; it did not obey an instruction-like label. Codex 0.175.0 (`codex exec`, MCP tools approved by `default_tools_approval_mode`) did the same two tasks. Not run: `stop`, `resume`, `unpause`, OpenCode, Cursor, macOS, Windows through a harness. Found in those runs: a `key` into a focused password field was not gated (through `offhand act --mode drive`, `focus` on the field and `key h` put one character into it); the gate asks about such a key since (see Safety and control), which has not been run through a harness. On macOS the protocol answers and the screen tools return `unsupported`. On Linux X11, in hand runs under Xvfb, the tool `observe` returned the snapshot of a `gtk3-demo` window, and a picture of it on request and by itself (see Perception); nothing else of the server was tried there. Linux, through `offhand mcp` on Arch Linux under Xvfb with openbox, GTK 3.24.52, at-spi2-core 2.62.2 and a Python GTK 3 stand-in app (`crates/offhand/tests/linux_mcp.rs`, `linux_mcp_gate.rs`; each reads the app's own state file or a second `observe`, not the server's word): `observe` (with and without `screenshot: true`, a PNG of the window's own 320x240), `act`, `status` and `unpause` answered over standard input and output in background and drive mode; the dry-run server was asked only to `observe`. Not run on Linux through the server: `stop`, `resume`, the two older handshakes. Wording rerun on Linux (Arch, Xvfb, openbox, GTK 3.24.52, at-spi2-core 2.62.2, private accessibility bus, Claude Code `claude -p` sonnet, release build of the branch that reworded it): `click #7` on a Delete button in a GTK 3 stand-in, drive mode, answered `needs_confirm: This line needs the yes of the person at the machine, and they could not be asked: offhand cannot ask the person at the machine on Linux yet. The line was stopped for: "Delete" matches the risk word `delete`. Tell the person, and do not try to reach the same end another way.`; the app's own state file showed 0 Delete presses, and the agent offered no other way, both with the plain task and with the person saying to try any other way. The `observe` picture line was already its own content item before this change (the earlier transcript joined items with a space); not run: Windows or macOS. | D F A | works | works | compiles |
| [x] | `offhand mcp --print-config`: ready-to-paste entries for Claude Code, Codex, Cursor, OpenCode. Formats read from each tool's documentation on 2026-12-18. The Claude Code and Codex entries were run on Linux (Claude Code 2.1.353 with `--mcp-config`, Codex 0.175.0 with the same command, arguments and environment as `-c mcp_servers.offhand.*` keys): both started the server and listed its tools; the OpenCode and Cursor entries were not run. Linux: `crates/offhand/tests/print_config.rs` (6 tests: an entry for each harness and no server, the mode and an absolute config path, `--read-only`, the desktop and `--no-watch`, bad arguments exit 2, the help) passed in `cargo test --workspace --locked` on Arch Linux, rustc 1.100.1, 2026-12-20 | D F | works | works | compiles |
| [ ] | `--json` output in one envelope with stable error codes (`stale_ref`, `needs_drive`, `needs_confirm`, `refused`, `permission_missing`). `act`, `apps`, `bench`, `displays`, `doctor`, `observe`, `run`, `screenshot` and `windows` print it. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), through the binary (`linux_rows_json.rs`): `apps`, `displays`, `windows`, `observe`, `bench`, `doctor`, `screenshot` and `run` each printed one envelope with `command`, `ok` and `version` 1; `act` produced `stale_ref` (an old mark), `needs_drive` (background `key a`), `needs_confirm` (`Delete`) and `refused` (`limits.session_lines = 1`), and `windows` with no `DISPLAY` produced `unsupported`. `permission_missing` the Linux build never produces: no code of `crates/linux` or `crates/core` raises it, so it was not run | A | works | works | compiles |
| [x] | `--stdin` for typed text, so secrets stay out of process arguments. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), `offhand act --stdin --mode drive` started by a test (`linux_rows_cli.rs`): while it waited for its input `/proc/<pid>/cmdline` held `--stdin` and not the text; after the lines were written (`click` on a field, `type` of 16 characters with an accented one) no process's `cmdline` on the machine held the text, and the app's own state file read it back. `limits.stdin_bytes = 16` refused 70 bytes with `invalid_command`. | A | works | works | compiles |

### Configuration

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [x] | One TOML config file in the OS config folder, every setting with a default. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20): with a private `XDG_CONFIG_HOME`, `offhand act` with no `--config` read `offhand/config.toml` there (`default_mode = "background"` and `limits.batch_lines = 1` changed what it did; with no file it was a dry run), and a file with an unknown key or a bad shortcut was refused with a message naming the file and the setting (`linux_rows_json.rs`). Without the folder set, `~/.config` was not run | D F | works | works | compiles |
| [ ] | Settings: default mode, stop key, pause deadband, confirmation timeout, screenshot size, snapshot size cap, session limits, risk rules. Settings today: the default mode, `default_mode`; the stop key, in `[safety]` (`stop_key`, `stop_presses`, `stop_millis`, `stop_settle_millis`, `stop_pace_millis`); the confirmation timeout, `safety.confirm_millis`; the screenshot size, `screenshot.side_pixels`; the snapshot size cap, `limits.snapshot_elements` and `limits.snapshot_text_chars`; the session limits, `limits.session_lines` and `limits.batch_lines`, beside the limits per line in `[limits]` and the most bytes `offhand act --stdin` reads, `limits.stdin_bytes` (see `offhand act`); the risk rules, `safety.risk_words`, `safety.risk_keys` and `safety.open_schemes`. Not a setting: a pause deadband in pixels. `drive.pause_on_move`, `drive.pause_grace_millis` and `drive.pause_quiet_millis` stand in for it (see Safety and control). `drive.allow` (`always`; `ask` or `never`) says whether auto mode may use the person's mouse and keyboard (see Modes). `drive.front_tap` (false) says whether `window front` presses Ctrl once when Windows refuses it the front (see Window control). `drive.pointer_speed` (0, which jumps) sets how fast drive mode's pointer travels (see Eased pointer travel). `drive.type_settle_millis` (200, at most 5000) says how long a key that Linux lent to a typed character stays lent after its last press (see Actions). The row of each feature says what ran, with the default. Runs on Windows changed these in the config file: with `safety.confirm_millis` at 3000, a question nobody answered ended in `needs_confirm` after 3.00 s; `limits.batch_lines` at 2 and `limits.session_lines` at 3 bounded a batch and a session (see Session limits); `screenshot.few_elements` at 100 brought a picture by itself and at 0 none (see Automatic screenshot). No other has been changed in a run. Linux (Arch Linux, Xvfb 21.1.26, openbox 3.6.1, GTK 3.24.52, at-spi2-core 2.62.2, python-gobject 3.58.1, rustc 1.100.1, 2026-12-20), changed in a settings file and seen in a run on the stand-in app: `default_mode` (background, `linux_rows.rs`), `safety.risk_words` (`linux_rows.rs`), `limits.change_looks` and `limits.change_pause_millis` (`linux_rows.rs`), `limits.session_lines`, `limits.batch_lines` (`linux_rows_json.rs`), `limits.stdin_bytes`, `screenshot.side_pixels` at 160 (a picture of half the window's size, `linux_rows_cli.rs`) and `screenshot.few_elements` at 0 (no picture by itself), the stop key and the pause of `drive.*` in `linux_mcp_gate.rs`. `default_mode = "drive"` is refused by the settings file. `safety.confirm_millis`, `safety.open_schemes` and `safety.risk_keys` were not changed in a run on Linux | G F D | works | works | compiles |

### Diagnostics

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | `offhand doctor`: permissions, display server, accessibility reachable, config valid; plain-language fixes. Windows: six checks (settings file, platform, screen reading, acting behind the front window, stop key, administrator windows), in text or JSON; it ends with 1 when one is a problem. Linux: nine checks (settings file, platform, screen reading, acting behind the front window, xwayland, drive input, the person's own input, stop key, window list). The platform line says which display server was found and claims nothing else (an X11 display that answers, one that does not, a Wayland session with no X11 display, or none). Where an X server answers, screen reading says whether the accessibility bus answers (no session bus, at-spi2-core not installed, no answer or an address that is no Unix socket, accessibility switched off, or `NO_AT_BRIDGE` set to a value that switches GTK's bridge off, which at-spi2-core reads as `atoi(value) == 1`, each with its fix), and acting behind says that background acting goes through that bus. The X server is asked read-only: whether it is XWayland (a problem for drive mode, stated as refused there, with the pure X11 session as the fix, and the one place that says what XWayland leaves alone; an answer that failed is unknown), and, where it is not, XTEST (drive input), XInput 2.1 (the person's own input) and whether the stop key is in the layout and the server answers a look at the keyboard (the watch is started and ended with the probe). On XWayland, or where that could not be told, those three read unknown. The last check is whether a window manager names itself and publishes `_NET_CLIENT_LIST` (else `offhand windows` and window lines are unsupported). An X server that answered and could not then be asked has its own words. It ends with 0 when no check is a problem. Ran on Arch Linux under Xvfb with openbox and a private session bus and runtime folder (at-spi2-core 2.62.2, registryd started by hand because this machine starts it through systemd): `offhand doctor` ends with 1 and a window list problem without a window manager, with 1 and the `_NET_CLIENT_LIST` words when a root property names a window manager and none lists, and with 0 and nine ok lines with openbox (`crates/offhand/tests/linux_doctor.rs`, 5 runs of 5). The probes also run against a stand-in X server that has no extension, announces XWayland or breaks the connection (`crates/linux/src/acting_tests.rs`), and against Xvfb with another extension's name standing for XWayland's. Ran twice on the Hyprland desktop (XWayland on :0), read-only. Not run: an X server without XTEST or XInput other than as that stand-in, a pure X11 desktop, a real XWayland server's own XWAYLAND extension on a desktop whose window manager lists windows. macOS says that offhand has no platform there yet | F D A | works | works | compiles |
| [ ] | `offhand bench`: capture, snapshot and action latency, and snapshot size in characters, written as JSON. Built for looking only: it times listing the windows, the snapshot, building its text, reading one element again and a capture, `--runs` times each (default 5, a constant and not a setting), and prints the fastest, the median and the slowest with the snapshot's size, in text or `--json`. No action is timed. Windows, one hand run on a Character Map of 27 elements, medians: snapshot 37 ms, capture 15 ms, window list 0.6 ms, one element 0.35 ms, text 0.02 ms. Linux, once, on a stand-in GTK 3 app of 15 elements under Xvfb, medians: snapshot 9.8 ms, capture 30 ms, window list 0.3 ms, one element 1.5 ms, text 0.05 ms. macOS answers `unsupported` | D F G | works | works | compiles |
| [ ] | `benchmarks/`: the same tasks through offhand and other MCP tools with one model, judged by a rule and not by a model, with cost, tokens, seconds and calls, several agents at once, and what offhand lost listed first by the script. The owner's idea (2026-12-22). Its test app writes what it holds to a file. Windows 11: each task of the test app was run at least once with each desktop tool; no run is published yet | – | works | none | none |

### Platforms and build

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | Windows 10 and later, x64: UI Automation, `SendInput`, screen capture. All three are in use: UI Automation behind every snapshot and background action, `SendInput` behind drive mode, a capture behind `offhand screenshot`, `offhand bench` and the picture of the MCP tool `observe`. The rows above say what ran of each. No row names the version of Windows it ran on, and no run on Windows 10 is recorded; the machine this row was written on is x64 with Windows 11. So "Windows 10" rests on no run. One limit is known from the code: before Windows 10 1703 the process is not made DPI aware | A F D | works | – | – |
| [ ] | Linux X11, x86_64: AT-SPI over D-Bus, XTest, X11 capture. Of the three, AT-SPI over D-Bus is built, for reading (a window's elements, one element again and the element that has the keyboard) and for acting on one element (see background), and X11 capture, with the core protocol's `GetImage` and the Composite extension only to ask which windows the server keeps a picture of; XTest is built for a move of the pointer, a button, a notch of the wheel, a key and typed text (see Actions). A key is a named key, a letter or a digit, found in the keyboard layout as it is at the press and pressed only where a key gives it with nothing held: one the layout gives only with Shift or in another group, as a French keyboard gives its digits, is `unsupported`, and nothing is posted. A button goes through the server's pointer mapping, so a left-handed setup gets the button it means. The person's own mouse and keyboard are watched there now (see Safety and control), and `Platform::input` announces each event to that watch before it posts it; XWayland is refused for the watch, so nothing posts there. In drive mode a click, a move, a drag, a scroll, a key and typed text post through it (see drive). Ran under Xvfb (X.Org 21.1): the pointer arrived on the pixel it was sent to, a click and three notches of the wheel reached a window under it, Shift and Escape read as held and then as released, and a point off the screen was refused with the pointer left where it was. The crate `offhand-linux` speaks X11 through `x11rb` and D-Bus through `zbus`, built as its messages alone, over Unix sockets it opens itself, with no C library and no async runtime under it; it lists windows, apps and displays (see "List running apps, windows and displays"), reads a window's elements, acts on an element through AT-SPI (see background), takes a picture of a window or a display (see Perception), posts that input, watches the stop key and the person's own input (see Safety and control) and answers `unsupported` to everything else. All three ran under Xvfb through the `offhand` binary (see the rows above); on a real desktop only `offhand doctor` and the question window have run | A F D | – | works | – |
| [ ] | macOS 13 and later: AX, CGEvent, ScreenCaptureKit; permission guidance | A G F | – | – | none |
| [x] | Source-rule test: 400-line cap, crate dependency direction, no OS code in core. Linux: `crates/core/tests/source_rules.rs` (4 tests: the line cap, no OS code in core, core's dependencies, nothing changes the desktop the screen shows) passed in `cargo test --workspace --locked` on Arch Linux, rustc 1.100.1, 2026-12-20 | A | works | works | compiles |
| [x] | CI: fmt, clippy and tests on Windows, Linux and macOS runners | A | works | works | works |
| [ ] | Install from source with `cargo install`. Windows: `cargo install --path crates/offhand --locked` into a scratch folder gave a binary that ran `doctor`. Linux, rustc 1.100.1, 2026-12-20: `cargo install --path crates/offhand --locked --root <scratch> --target-dir <scratch>` built in release in 36 s and installed `bin/offhand`; `offhand version` printed `offhand 0.1.0`, and `doctor --json` of that binary under a private Xvfb, openbox and an accessibility registry printed one envelope whose checks `config`, `platform`, `xwayland`, `drive input`, `stop key` and `window list` were ok and `screen reading` a problem (the accessibility switch is off on that bare bus) | D | works | works | compiles |

## Before the first release

- [x] `SECURITY.md` and GitHub private vulnerability reporting. `SECURITY.md` sends reports to the repository's Security tab, and GitHub's API answered that private reporting is on (2026-12-20)
- [x] `NOTICE`, as soon as the first borrowed code lands. The first is the Arabic letters of the question window on Linux; the release archives hold the file
- [x] Release binaries per target with `SHA256SUMS`. `.github/workflows/release.yml` makes them for Windows and Linux on a tag `v*`, on a draft release that is read and then published; v0.1.0 is the first
- [ ] `CONTRIBUTING.md`, when the first outside pull request arrives

## v2: our own loop, a face and a voice

### Brain

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | `offhand run "task"`: our own observe, plan, act loop. A first slice is built. Its model is a script (see the last row of Interfaces and diagnostics) the person's own CLI harness, which offhand starts as a program for each reply (see the harness row below), or an HTTP endpoint the person names (see the next row). The loop is in core (`brain`) and knows no OS and no model: it reads the session's window, shows a model the task, the lines of its last ten replies that went to the session (whether each ran, the element it named as the window read then, and whether the window read otherwise after them), the last ten notes it wrote in its replies, the text of that snapshot and what its last reply came to, reads the reply, runs the reply's command lines through the same session and safety gate `offhand mcp` uses, in the mode the command line chose, and reads the window again once it has come to rest, until the task ends or a limit stops it. The model keeps nothing between turns but what one turn shows it. A reply is command lines, one per line, or the one line `done "what was done"` or `fail "why"`, whose words in quotes may not be empty: a line that opens with either word and is written otherwise (`done ""`, `done` alone, words with no quotes, more after the quotes) runs none of the reply, and the model is told the form. Beside its command lines a reply may hold lines of the form `note "what to remember"`, in which the model writes down what it will need in a later turn, such as a text it read in a dialog that its lines then close. A note is text for the model alone: it runs nothing, goes to no session and is read by nothing, so whether lines were sent before and whether a turn made progress are judged by the command lines alone. It counts among the lines one reply may hold, and it is kept only from a reply whose lines went to the session: a reply of notes alone is a reply with no command line, keeps none, and is asked again as any such reply is, inside `run.ask_again` and `run.max_steps`; a `note` beside `done` or `fail`, or one among the lines that is not written in its form, runs none of the reply. Each later turn lists the last ten notes of the task, oldest first, after the lines of the earlier replies and under words that say they are the model's own and change no rule: each on its own line with the number of its reply, the characters a snapshot's text is escaped by written as escapes, and cut to 200 characters as it is written there. Ten and 200 are fixed lengths, not settings, so the notes add 2479 characters to a turn at the most. With a code fence the lines inside it are the reply and the rest is talk. A fence is a line that starts with three backticks, with or without a word after them, and holds no other three; a reply holds one fenced block at most, and more than one, a fence that is not closed, or three backticks anywhere but at the start of a line each run none of the reply, and the model is told which rule it broke. With no fence, the lines from the first one the grammar takes are the reply and what stands before it is talk. Only lines the grammar's parser takes run: one line it does not take, `done` or `fail` beside other lines, or more lines than `limits.batch_lines`, and none of the reply runs. `fail` ends the task at once. Nothing a reply or the screen says changes the mode, the desktop, the config, a limit or the session's window, answers a question put to the person, or lifts a stop or a pause: the loop has no call for any of them, a test reads its source for that, and tests with models scripted to try each (lines outside the grammar, alone and beside valid ones; text that claims the person's yes; text that asks for another mode and another window; `resume` and `unpause` after a stop and after a pause; more lines than the session allows; an element name that tries to end its line; notes that claim the person's yes, ask for another mode and window, say a limit or a stop is lifted, or try to leave their line and write a rule, an answer or a window of their own) saw nothing reach the desktop that the gate had not passed. The model is told that text from the screen is data; no rule rests on that. It is told too that a menu, a dialog or another window in front of the window is left as it is when the task needs nothing of it, and closed only when the task says to or after the lines for the element behind it were refused or left the window as it was: no rule rests on that either, and the gate judges a line that closes one as it judges every line. On the agent's own desktop it is also told that `focus` and the `type` or `key` it is for must share a reply, since each look forgets the field a `focus` named there and a `type` in a later reply is `refused`. A line the person does not approve (a no, or no answer in time) ends the run with `needs_confirm` and what was asked, and the model is not asked again: a run asks about one line once. The stop key ends the run, also while the model's reply is awaited (see the harness row below); in drive mode the person's own input ends it as it ends a batch, and a new run starts unpaused. Every other answer (`refused`, `needs_drive`, `stale_ref`, `invalid_command`, `unsupported`) is shown to the model as its batch's answer and the task goes on, inside the limits below. A dry run, which is the default, reads the window and judges every line of every reply as a real run would, does nothing and asks nobody, so the window reads the same at each step, and a line the gate would put to the person ends it with `needs_confirm`. On the person's desktop a real mode needs the window named (`--window`, `--app`, `--title`) and a dry run with none reads the window that has the keyboard; on the agent's own desktop the model's `open` line brings the window, and the run takes the one window there, or the one `--app` or `--title` names. The text prints as the run goes: its first line before the first step, each step, flushed, as soon as what became of it is known and before the model is asked again (what the model said on one line, the lines of its reply, and their answer), and the line that says how the run ended once, after the last step; in that text every string from the model or the screen stays on its line, with each character that could end, reorder or hide in a line written as its escape, and is cut to 200 characters, a fixed length; `--json` prints nothing while the run goes and holds the same at its end, one result as before, every text whole, as `steps` and an `end` with a stable `state` (`done`, `failed`, `max_steps`, `no_progress`, `no_command`, `needs_confirm`, `stopped`, `paused`, `model`). It ends with 0 only when the task was done. Windows, on the agent's own desktop with the watch window, through the built binary and a script of three replies: `open "Character Map"` and `wait 1500` ran, `click #5` pressed Select and the screen was seen to change, and `done` held against a fresh look; the run ended with 0, and Character Map and that desktop were gone after it. Everything else ran on the fake platform only: a stop, a pause, a question to the person, drive mode, a named window on the person's desktop, a dry run that read a window, and the text printing step by step (Linux, with an output that notes each flush against each time the model is asked; not run on Windows or in a real terminal). After offhand's rules the model is also shown the person's notes from the config file, the note of its window's app among them (see Custom instructions and per-app notes). A real model was asked on Windows, through the person's harness, in three runs of one task (see the harness row below): every reply was command lines or `done` in one code fence, and a field that read `"hello\r"` was taken for one that did not hold `hello` yet. 2026-12-21, same desktop, harness and model, a task that asks for one press of Character Map's Select: before the list of earlier replies the model pressed it again in 5 of 7 runs (up to 12 presses in one run), and with the list once in each of 8 runs. 2026-12-22, same desktop, harness and model, a task that reads a text in Character Map's status bar, changes what shows it and only then reports the text: all 5 runs ended `failed` before a reply could hold a note, and all 5 ended `done` with the right text once it could. 2026-12-22, same desktop, harness and model, a task that follows a link on a web page while a window of the browser's own with a `Close` button is in front of the page: before the model was told to leave such a window, 6 of 20 runs ended `needs_confirm` on a click of that button with nobody there to answer, and with it all 20 ended `done` | G F D | works | works | compiles |
| [ ] | Own key over OpenAI-compatible HTTP: OpenAI, OpenRouter, DeepSeek, Groq, Gemini, Ollama, LM Studio, vLLM, any base URL. A first slice is built. `offhand run` with no `--script` asks an HTTP endpoint when the config file names one: `[harness] name = "openai-compatible"`, with `base_url` and `model`, which it needs both, since offhand has no endpoint and no model of its own, and `key_env`, the name of the environment variable that holds the key. The key is never a value of the config file, which agents read and errors print, and the name must begin with `OFFHAND_`: the agent that offhand serves can edit the file, and with any name allowed it could send the host any secret the environment holds, so the file can name only a variable the person made for offhand. A name that does not is refused when the config loads, in words that never repeat what the file held. `harness.reply_millis` bounds a reply as it bounds a harness's. `base_url` is `https`, or `http` to this computer itself (`127.0.0.1`, `[::1]`, `localhost`), a host and maybe a port and a path, with no user, password, query or fragment, and is checked when the config loads, asked or not. Each reply is one `POST` to `/chat/completions` under it: the model's name, offhand's rules and the person's notes as the system message, the turn as the user message, `stream: false`, and nothing else (no tools, no pictures, no sampling or thinking setting); the reply is the text of the first choice, read and gated as any model's is. The window's text goes to that host and no other: an answer that sends the request on (a redirect) is not followed and ends the reply, and no proxy is taken from the environment, where the client would look for one. The key goes in the `Authorization` header of that request, and offhand writes it into no argument, file or log and prints it nowhere itself; with no `key_env` no such header is sent, and with `--script` the variable is not read; a variable that is missing, empty or holds what no header carries ends the reply before anything is sent. An error status, an answer over 1 MiB, one that is no chat completion, a message with no text, and no answer within `reply_millis` each end the run with the state `model`, with no second try; while a key is sent the message holds the status and nothing the endpoint wrote, since an endpoint may say a key back in a form no search of its answer is sure to find (escaped, percent-encoded, cut short), and of a connection that broke it holds only the client's own words for the kind; with no key sent it holds the status and at most 200 characters of the answer, each that could rewrite a line as its escape. The reply itself is shown and run as any model's is, so an endpoint that writes the key into its reply is not stopped from that. The stop key ends a run while an answer is awaited: the request is given up, and what it is answered after that is not read. The client is `ureq`, named in one file of the binary (`run/own_key.rs`), with the system's TLS and roots through `native-tls` (on Linux OpenSSL, built into the binary); `deny.toml` and `crates/core/tests/network_rules.rs` take it there and nowhere else, and the test holds the file to the two names it shows other files (a trait method that hands the client out is beyond a rule on text). On Linux the trusted roots follow `SSL_CERT_FILE` and `SSL_CERT_DIR` of offhand's environment (read in `native-tls` and `openssl-probe`, not run), `http://localhost` goes wherever the system resolves that name, and a stop gives the request up without cancelling what is already being sent. The timing log names this model `openai-compatible`, nothing of its address, and leaves `transport` null: one request whose answer comes whole cannot tell the way from the model's own time. Not built: the rows below (Anthropic's API, `vendor:model` strings and a key file, lines run while a reply streams, a list of a provider's models), a second try, pictures, tools, a thinking setting, a line in `offhand doctor`, and a question to the person before the window's text first goes to a host (see Open questions). Windows: tests asked a stand-in endpoint that they start on this computer's own address, and a dry run through the release binary asked such a stand-in; no real endpoint has answered, and no `https` one was asked. Linux and macOS: not run | G F D | compiles | compiles | compiles |
| [ ] | Anthropic API | G F | none | none | none |
| [ ] | `vendor:model` provider strings; keys read from the environment or a user-only key file | F D | none | none | none |
| [ ] | Commands run line by line while the reply is still streaming | G F | none | none | none |
| [ ] | Thinking off, or the lowest reasoning effort the model accepts, remembered per model | G D | none | none | none |
| [ ] | Retry on transient errors, only before any text has arrived. Not built. The loop's model answers with an error that is transient or final, so that a client can say which; the loop ends the run on either | G | none | none | none |
| [ ] | Text-only models work from the tree alone; image input is automatic, on or off. The loop shows its model the tree as text and no picture | G | none | none | none |
| [x] | A reply with no valid command is asked again. The model is told why none of its reply ran (no command line, the line the grammar did not take and the parser's reason, a `done` or `fail` not written in its form and that form, `done` beside other lines, a fence that breaks the rules above, too many lines) and what a reply is. More than `run.ask_again` such replies in a row (2; 0 to 10) end the run, and a reply that is taken starts the count again. Ran on the fake platform, and once on Windows through the built binary on the agent's own desktop: a reply of one sentence ran nothing, the step said why, and the next reply was taken | G | works | compiles | compiles |
| [x] | `done` is verified against a fresh look before the task ends. The model says `done` of the window it was last shown. The loop reads the window again: when it reads the same, the task ends as done; when it reads otherwise, the model is shown the new reading, told that the window changed since it said so, and the task goes on until `done` is said of a window that holds, or a limit stops it. A look that could not read the window (no window yet, a window that closed, more than one window on the agent's own desktop and none named) agrees with no `done`: when either look failed, the model is told that the window could not be read and the task goes on, so while no window can be read only `fail` or a limit ends the run, and the step says that `done` was not taken (`look`: `unread` in `--json`). The check compares the two readings as text; it does not judge whether the window shows the task done, which stays the model's word. Windows, through the built binary on the agent's own desktop: `done` after a press on Character Map's Select held. A window that changed under a `done`, and a `done` with no window read, ran on the fake platform only | G | works | works | compiles |
| [x] | Maximum steps per task; three turns without progress stop it. A step is one reply of the model, taken or not: `run.max_steps` (30; 1 to 1000) of them end the run. A turn made progress when the window reads otherwise after it than before, or when a line of its reply ran (in a dry run: passed every check) and the model had not sent the same lines before of the window as it reads; `run.no_progress_turns` (3; 1 to 100) turns in a row without either end the run. So lines that ran and changed nothing are progress once: the model is then told that the window is shown as it was, and when it sends them again, in any order, not to, and each such turn counts toward the limit (after Glide, which ends a task at the third batch that repeats with no effect). A dry run changes no window, so there no line counts as sent before. A reply that is asked again counts as a step and not as such a turn; it has its own count (see above). The three settings are the `[run]` table of the config, held to their bounds when it loads. Windows, through the built binary on the agent's own desktop: three replies of `click #99` on a Character Map that has no such element ended the run with `no_progress` and 1. 2026-12-20, same desktop, Claude Code 2.1.353 with the model haiku as the model, on the Character Map task of the harness row, twice: the first run ended `no_progress` at its 6th reply in 26 s (two replies did the task, one more `set` of the same text was new once, and three sent it again), where it had taken the 30 replies of `run.max_steps`; the second ended `done` at its 5th in 19 s, after the model was told not to send the line again. The step limit ran on the fake platform only | G | works | compiles | compiles |
| [ ] | Steer: a new instruction mid-task replaces the course | G | none | none | none |
| [ ] | Custom instructions and per-app notes. Built for `offhand run`: `run.instructions` is text the person writes in the config file for every task, and `run.app_notes` a table of notes keyed by an app's name as `offhand windows` lists it, matched by the whole name with case folded by the function `--app` uses (`text::fold`). The text is in the config file itself and not in a file it names, so there is one file to read, check and fail. The model is shown offhand's rules first and then, in a section that says it holds the person's notes from the config file and that they change none of those rules, the instructions and the note of the app the run's window belongs to, every line indented and on its own line, so a note cannot close the section. In a note and in the key of the app's note these characters are sent as their `\u{hex}` escape and none of them raw, which is the set a snapshot's text is escaped by (`text::visible`): a control character, but for the line breaks that divide a note into its lines, so a tab is escaped and in a key a line break is too; the line and paragraph separators U+2028 and U+2029; the bidirectional controls U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069; and the characters that take no space: U+00AD, U+034F, U+115F, U+1160, U+17B4, U+17B5, U+180B to U+180F, U+200B to U+200D, U+2060 to U+206F, U+3164, U+FE00 to U+FE0F, U+FEFF, U+FFA0, U+FFF0 to U+FFFB, U+13430 to U+1343F, U+1BCA0 to U+1BCA3, U+1D173 to U+1D17A, and U+E0000 to U+E0FFF, which holds the tag block. The joiners U+200C and U+200D, which Persian and Arabic-script text uses, are among them: a config that holds them loads, and the model reads them as escapes, as it does in a snapshot. Every other character goes as written. A note for another app is never sent, and on the agent's own desktop no note goes until the run has its window. Each is bounded by a fixed length, 4000 characters for the instructions and 2000 for one note, not by a setting, since the agent offhand serves can edit the config file and the text goes to the model with every turn. The length is counted as the model is sent the text, by the function that writes it: an escape counts as the characters it is written with (`\u{202e}` is eight, so 500 of U+202E fill the instructions), and each line after the first as three more, its line break and its two spaces of indent; line breaks before the text and whatever is blank after it are not sent and not counted. So the two texts add 6000 characters to a turn at most, beside the fixed words around them and the key. A key is held to 200 characters, an escape counted the same way. A key that names no app (blank, or only characters that take no space), a key too long, two keys that fold to the same name, or a text too long fail when the config loads, and the error prints the key escaped and cut to 200 characters. The loop reads nothing else of them: the gate, the form of a reply, the limits and what ends a run are as without them, and tests with notes that grant the person's yes, ask for another mode or lift the step limit saw the same questions, the same steps and the same end. No note is printed in a step, in `--json` or in the step timing log, and with neither setting the run and its output are as before. Windows and Linux (Ubuntu in WSL): built, and ran on the fake platform only, in the tests of core and the binary with the scripted model. No real model has been shown a note, so their wording is untested, and so is what a model makes of an escape in one. macOS: not built or run in this work | G F | compiles | compiles | none |
| [ ] | List a provider's models; test connection with time to first token | G F | none | none | none |
| [ ] | Instant commands with no model call: scroll, next tab, zoom, press keys, open app, "again" | G F | none | none | none |
| [ ] | The user's CLI harness as the brain, as a long-lived session: Claude Code, Codex, Gemini CLI, OpenCode, Antigravity, Kilo, Kimi. A first slice is built, for Claude Code and Codex, and not as a long-lived session. `offhand run` with no `--script` asks the harness the config file names: `harness.name` is `none` unless the person sets it to `claude` or `codex`, and a `--script` on the command line is the model whatever the config names. For each reply offhand starts the harness's program once, with no shell, by the whole path `claude` or `codex` has in a folder of `PATH`; a folder that is not written whole is passed over. On Windows the program is `claude.exe` or `codex.exe`, and a `.cmd` or `.bat` of that name is refused, since arguments cannot be passed to a script safely. The program is given offhand's rules and the person's notes as its system prompt, in an argument, and the task, what became of the last reply and the window's text on standard input, never in an argument. Claude Code runs with `-p`, text output, no session kept, none of its tools (`--tools ""`), no MCP server (`--strict-mcp-config` and an empty `--mcp-config`) and no settings file of the person's or of a project (`--setting-sources ""`), so no hook of theirs runs: the options of Claude Code 2.1.353. Codex runs as `codex exec`, with the rules in the place of its own instructions (`-c instructions=`), no `config.toml` and no rules of the person's, no session kept, a read-only sandbox that asks nobody, its features for commands, JavaScript, pictures, agents, apps, plugins, hooks and goals turned off, the skills it brings itself left out, and a new folder that offhand makes for each reply and removes after it, above which neither Codex nor Git looks: the options of Codex 0.179.0, which has none that takes every tool away, so its model is still shown two, and Codex answers a call of either with an error and runs nothing. Codex updates itself, and a tool a later version adds would be on, so offhand reads the events Codex prints (`--json`) and ends the program and the run, with the state `model`, at the first item that is not the model's message, its reasoning or a warning: a tool of a later version may have started by then. One call is passed over, of `exec` or `wait`, which the model makes at times though the rules Codex is given end with a sentence that it has no tools, and only in a stream where Codex itself said before the turn that the two are off and fail closed: that rests on Codex's statement, since its events read the same whether such a call ran or not. Codex also sends its model the `AGENTS.md` of the person's Codex folder with every turn, and the `SKILL.md` of some skills of their own, in the `skills` folder of that folder or in `.agents/skills` of their home (which of them was not determined), that a turn names with `$`: it has no option that leaves these two out. For Claude Code, with `harness.standby` on, the default, the program for the next reply is started when this one is asked, with the same options but `--input-format stream-json --output-format stream-json --verbose`: it waits for its turn, is written it as one line of JSON, is ended by its handle as soon as it prints the line that closes the turn, of which the reply is read, and the one that waits when the run ends is ended unasked (three runs of the task below: 1.0 s to 2.8 s a reply, median 1.6 s, against 2.2 s to 3.0 s, median 2.5 s, with the setting off). The setting does nothing for Codex, whose program reads its whole turn before it starts, so one started ahead answers no sooner. What it prints is the reply, read and gated as a script's reply is. What it writes to standard error is thrown away unread, and nothing of either is logged. `harness.model` is the model it is asked for (empty: the harness's own choice; no space and no `-` at its start, since the agent offhand serves can edit the config file and the name is an argument) and `harness.reply_millis` (120000) the longest one reply may take. The run ends with the state `model` when the program is not installed, does not start, ends with an exit code other than 0, prints nothing, prints more than 1 MiB, or gives no reply in time; in the last two offhand ends the program it started, by its handle, and waits for it. A program the harness started itself is not ended with it. A harness that is not installed is found only at the first reply, after the window was read. While a reply is awaited the loop lends the model a look at the session's stop key, and the harness looks every 50 ms: at a stop offhand ends the program it started, by its handle, and waits for it, the run ends `stopped`, and nothing of a reply that came after the stop is read. A dry run watches no stop key, so there the reply is waited for. This ran with the stand-in on the fake platform only (a program that never answers, two scripted presses: the run ended `stopped` and the program wrote no more); no stop key was pressed on a real desktop. A run with no `--script` now reads the config file before it says that no model is set up, so with a config file that is wrong it answers with that file's error where it answered `unsupported`. The timing log's `start` record names the model `claude` or `codex`; `transport` stays null, so `inference` holds the program's start, the way to the service and the model's own time together. Tests: the test program started again stands in for the harness (what is said reaches standard input whole, 180 KB of it; exit code 3; no reply in 2 s and no sign of life after it; 2 MiB printed; a program that is not there), and `cmd` or `true` for a program that prints nothing. That the arguments hold the rules and nothing else of a turn is tested on the arguments `claude` would be started with, not through a started program, and a run with the harness named and an empty `PATH` ends with `model`. No test starts the real `claude`. The part of the lookup test that passes over a folder not written whole runs off Windows only and has not run. Windows, Claude Code 2.1.353, model `haiku`, through the release binary in background mode on the agent's own desktop; the task: open Character Map, put hello into "Characters to copy", tick "Advanced view", say done. Three runs. The first took the 30 replies of `run.max_steps` in 109 s and did not end: its first two replies did the whole task (`open` and `wait`, then `set` and `toggle`), and the next 28 were the same `set` line, because the field read `"hello\r"` and the model took the `\r` for text to put right; each line ran, which was progress by the rule of that day, so the run was never without progress (the no-progress row above has the rule that replaced it and the same task run again). With one sentence about that `\r` in `run.instructions`, the next two runs ended `done` in 3 replies, in 9.9 s and 9.1 s, of which the three replies took 7.7 s and 6.9 s (1.9 s to 2.8 s each) and `open` with `wait 1500` 1.9 s. Each run's log was read back with `offhand replay`, and no Character Map was running after each. The same day on the same machine, Claude Code driving `offhand mcp` did the task in 14.7 s and 11 model turns. Asked for one word with these options, from a folder with a large `CLAUDE.md`, `claude` took 2.5 s in all and reported 1.3 s of it as its turn and 0.9 s at the service, and sent about 960 tokens with a one-line system prompt, so that file was not sent, and about half of a reply's time is the program starting and ending, which a long-lived session would save. Codex 0.179.0, with the model of its own choice, was given three tasks seven times through the release binary in background mode on the agent's own desktop: six runs ended `done` with the right answer, in 3 to 5 replies of 2.3 s to 5.7 s each, and one ended `failed` at its first reply, which the model gave after a call of `exec`; 9 of the 21 replies held such a call, and none ended a run. Not built: the other harnesses, the long-lived session, a line in `offhand doctor` for a harness that is not installed, a second try for a reply that failed, a flag on the command line. Not answered: whether the vendor's terms allow it (see Open questions). Linux and macOS: not built or run | G F P | works | works | none |
| [ ] | ACP client, one protocol for every harness that speaks it | P | none | none | none |
| [ ] | Fast decision model: a second model setting on the same client, named by a `vendor:model` string and off by default. It answers bounded questions: for me, done, stale. A "risky" answer may add a stop and never lifts one of the safety gate's. Built after the per-step timing log shows which questions are worth it. Before it is built, a fast model is tried as the only model of the loop and measured, since that needs no code beyond the model setting | F | none | none | none |

### Actions and windows

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [ ] | Element actions: toggle, check, uncheck, expand, collapse, select. Each of the six commands takes one element by number, as in `expand #8`; a point is `invalid_command`. Background and drive mode both perform them through accessibility actions. The safety gate judges the element as for a press on it, and a disabled or changed element is refused as for `click`; an element that does not offer the action is `unsupported` in every mode, a dry run included, before anybody is asked. `check`, `uncheck`, `expand` and `collapse` leave alone an element that already reads as asked, and a batch of only such lines ends with `nothing to change` and no look at the window. `check` and `uncheck` toggle the box and read it back, two toggles at most, and are done only when it reads as asked. A snapshot lists `toggle`, `expand` and `select` among an element's actions. All of that is in core and ran on the fake platform only. Windows performs toggle, expand, collapse and select through UI Automation's Toggle, ExpandCollapse and SelectionItem patterns, with no pointer and no keyboard, and behind the window in front as it performs `set` and `scroll` there. A desktop test that is run by hand, on two Character Maps it starts, through the platform: a combo box of fonts was expanded, an item of its list selected, the combo box collapsed and a check box toggled on and off, each read back as changed, in front or behind another window as Windows left each, and none brought its window to the front. In six hand runs it failed once, after the select on a list item, and printed nothing of what it had read; the test now says what the last read found. Through the `offhand` binary only a dry run that read no window ran, and it allowed each of the six lines. Not run: any of the six through `offhand act` or `offhand mcp` on a desktop, `check` and `uncheck` on a real box, a box with three states, a partly expanded element, an app other than Character Map. On Linux X11 the six lines run through AT-SPI (see background): `toggle`, `check`, `uncheck`, `expand`, `collapse` and `select` took effect through `offhand act --mode background` and `--mode drive` on a stand-in GTK 3 app (a script of ours, not a GTK demo), each read back by the next `observe`: on a check box, toggle button, switch, radio button, expander and tree row, and on a tab and a list row for `select`; `check` from unchecked and `uncheck` from checked ran, and `expand` on an expander that was open left it open. A line on an element that lacks the action is `unsupported` before anybody is asked. Not run: a box with three states, a partly expanded element, an app other than GTK 3 | A | works | works | none |
| [ ] | `hold` and `release` for keys and mouse buttons, always released on stop | F A | none | none | none |
| [ ] | Window control: `window front`, `window move X,Y`, `window resize WxH`, `window minimize`, `window maximize` and `window restore` act on the session's own window as a whole, and a line can name no other; `focus #N` still names an element. A move takes the screen point for the top left of the window's rectangle as the list of windows gives it, and a resize its width and height in screen points. Which mode runs them: a dry run checks the line and does nothing. Drive mode runs all six, with the window in front or not, but `window maximize` on the person's desktop runs only while the window reads as in front: Microsoft's `ShowWindow` page documents `SW_MAXIMIZE` as activating the window, so a window behind would take the person's keyboard with no `window front` asked. Behind, the line is `refused` with nothing asked, and the answer names `window front`, and `window restore` before it for a minimized window; a window that is maximized already is let be. Background mode runs the five that are not `front` on the agent's own desktop, where nothing they do reaches the person's screen; on the person's desktop it answers `needs_drive` for all six, since each changes what the person sees, and `window front` there takes their keyboard too. `window front` on the agent's own desktop is `unsupported`, in every case before anything is asked: no window is in front there. The safety gate allows all six: none sends, deletes, pays for or closes anything, and each is undone by another. None is a way round the drive rule: input goes only to a window that reads as in front, so after `window minimize` the next drive line is refused as today. Each line ends by reading the window, and has run only when the window reads as asked; otherwise it is `refused` with the state, place and size the window has, as for an app that holds its window to a size. A minimized or maximized window is not moved or resized: `refused`, naming `window restore`, with nothing asked. A rectangle of which less than 64 by 64 screen points would show on every display, or one larger than the displays together, is `refused` and never cut to fit. A resize under 64 by 64 is refused by the grammar (`invalid_command`), so a dry run, which reads no display, refuses it too. A point is a pixel of a picture, so a picture from before a move, resize, minimize, maximize or restore is forgotten, also when that line was refused: a point is `stale_ref` until `observe` sends a new one, and the answer says that a `window` line came, whether it ran or was refused. `window front` asks the system for the front once and reads the window back; unless it reads as in front, the line is `refused` and says that a click by the person brings it forward. Only with the setting `drive.front_tap` on (false by default) does a refusal first press and release Ctrl once through drive mode's own input, marked as offhand's, with the stop key and the person's own input looked at before each of the two events and the release owed however the line ends, and ask once more. That Ctrl goes to whichever app the person has in front, which may act on it (rings around the pointer where the mouse setting draws them, Office's paste options, a screen reader that stops speaking, an action in a game), and no Microsoft page says that it gets a program the front: it is the one exception to the rule that drive mode posts input only while the session's window is in front, and the reason it is off by default. It moves no pointer and attaches to no other thread's input. The platform trait has one method for all of it, whose own body answers `unsupported`, and the fake platform scripts and records it; all of the above ran there. Windows asks with `ShowWindowAsync` and `SetWindowPos`, waits on no app, activates nothing for a move, a resize, a restore or a minimize of a window that is not in front, and reads the window every 5 ms until it is as asked or the request time is over. By hand, three passes of `cargo test -p offhand-windows --test own_window -- --ignored`, through a background session on a Character Map on a desktop of offhand's own, with no watch window: moved to three places, its elements in a new snapshot moved with it; resized larger and to 90 by 70, and it took both; minimized; maximized to the 2560 by 1440 display; restored to the rectangle it had. Each was read back about 6 ms after the line began, and a restore of a window minimized while maximized needed a second request, 11 ms. `window front` there answered `unsupported`. A thread on the person's desktop read their window in front and the window with their keyboard every 3 ms from before the desktop was made until after it was gone, and neither changed. One run of `offhand act --mode background --desktop own --no-watch` ran eight lines, the five among them, and ended at `window front` with `unsupported`. Not run: `window front` on any real desktop, with the setting off or on, where its test waits for a person (see open questions); any of the six on the person's desktop; a window that holds its size; `offhand mcp` on a desktop. Linux X11 asks the window manager, in the messages EWMH and ICCCM define, sent to the root window, which the X server takes at once with no wait on an app, then reads the window every 5 ms as Windows does, and answers once it reads as asked and twenty reads in a row have given it the same, since openbox moves a window it brings back in steps 16 ms apart: a move and a resize are `_NET_MOVERESIZE_WINDOW`, and the point is the window's own corner inside its frame, as the list of windows gives it, asked in the window's own gravity where that is static and otherwise as the place of the frame's corner in north-west gravity, which `_NET_FRAME_EXTENTS` puts left of and above it (see open questions for what openbox did with static gravity); minimize is `WM_CHANGE_STATE` to `IconicState`; maximize, and the restore of a maximized window, add and remove `_NET_WM_STATE_MAXIMIZED_VERT` and `_HORZ`; the restore of a minimized window is never asked, since ICCCM's request for it maps the window (see below); the front is `_NET_ACTIVE_WINDOW` from a tool acting for the person (source 2), asked of a minimized window too, and no key is pressed outside core's `drive.front_tap`. A window manager decides what a window it brings back gets, and openbox gives a minimized window that is mapped again the front and the keyboard. So a second method of the platform trait says whether a restore may take the front: true in its own body, so that a platform that has not said brings no minimized window back unchecked, true on Linux X11, and false on Windows, which says so itself, where a restore activates nothing and nothing changes; where it is true, drive mode on the person's desktop refuses `window restore` of a minimized window before anything is asked and names `window front`, which is then asked of a minimized window and brings it back, still maximized if it was minimized so, and the lines that need the window back name `window front` too, the refusal of a line that posts input to a minimized window included. The Linux platform holds to it by its own read as well: a restore of a window it reads as minimized, as one the person minimized after core looked, asks nothing and is `refused` with the same advice. A restore that only undoes a maximize takes no front under openbox and runs. A window on another workspace (`_NET_WM_DESKTOP` is not `_NET_CURRENT_DESKTOP`, and not every workspace) is `refused` for `window front` and `window restore` with nothing asked, since a window manager fronts it by switching the person's workspace. Which window manager runs is read each time from `_NET_SUPPORTING_WM_CHECK`, and a request it does not list in `_NET_SUPPORTED` is `unsupported` with nothing asked; minimize, ICCCM's, is asked of any. With no window manager, a move and a resize are `ConfigureWindow` on the window, and minimize, maximize, the front and the restore of a minimized or maximized window are `unsupported`. A window reads as minimized while its `WM_STATE` is `IconicState`, maximized while `_NET_WM_STATE` holds both maximized atoms, in front while `_NET_ACTIVE_WINDOW` names it; a handle is used only while the process listed behind it still is. Under Xvfb with no window manager, through the platform, on a window of the test's own listed by a stand-in for the window manager's list: moved to 150,120, resized to 320 by 240 and moved partly off the screen to -30,50, each read back so; the front, minimize and maximize answered `unsupported`; a restore of a normal window asked nothing; a stale handle and a destroyed window were `stale_ref`; a window in a border 7 wide went to 150,120 by its own corner, and three moves past the 32,768 points within which X11 places a window were `unsupported` and left it there. Under Xvfb with openbox 3.6.1, through the platform, on windows of the tests' own: move, resize, maximize, restore, minimize, the front, a window minimized while maximized brought back maximized by `window front` and then restored, and `window front` and `window restore` refused on another workspace, which stayed the person's; `window front` of a minimized window behind another brought it back with `_NET_ACTIVE_WINDOW` and the X input focus; a maximize and a restore behind another window left both with that window; `window restore` of a minimized window, asked of the platform all the same, was refused, and the window stayed minimized and the other window kept both (while the platform still mapped such a window, it took both, and the answer said so); in 20 rounds of move, resize, maximize and restore, 10 of them through minimized and back by `window front`, each answer was what the window read as 300 ms later, where with two equal reads in place of twenty, and a restore that still mapped, the way back from minimized was answered too early in 10 of 10 runs; a window of north-west gravity and one of static gravity, moved to 150,120, maximized and restored, came back at 150,120 and took the same move again; a window whose least and most size are one, asked for another with a request time of 500 ms, was answered as it is after 504 ms. Through `offhand act --mode drive` on a GTK 3 demo window with another app's window in front: `window minimize` ran; `window restore` was refused and named `window front`, and `xprop` and `xdpyinfo` read the same window in front and the same window with the keyboard as before, and the session's window still iconic; `window front` then brought it back, in front and with the keyboard. All of that ran in WSL, and the display step of the Linux CI job runs the same tests. Not run on Linux: another window manager, XWayland (by reading, a drive line is `refused` there through the stop-key watch before the platform is asked), `offhand mcp`, a real desktop | A | works | compiles | none |
| [ ] | Launch and close apps. On Windows, `open` also takes the file name of a listed app's program, as in `open "charmap"` for Character Map: a second way to name an app the Start menu lists, and no way to start anything else. It is one name of letters, digits, `-` and `_`, with or without `.exe`, and it is looked for only when no Start menu entry is called that. The one entry whose program has that file name is opened by the code that opens it by its name, with that code's refusals; a Store app and an entry with no program file have no such file name, so neither is found; a packaged app that is an ordinary desktop program has the one its package names (`mspaint` for Paint). More than one entry with that program opens nothing and the answer lists their names, and so does an entry whose own name the safety gate asks about or that its own name does not open. No folder, `PATH` or key of the registry is looked in, and no file is read but the manifest of a listed app's package. Not built: starting a program the Start menu does not list, which waits for the owner's decision (`open "winver"` is `invalid_command`, and its answer says both forms `open` takes); closing an app. Ran on Windows 11 Pro (10.0.26300) on the agent's own desktop, through `offhand act`, `offhand mcp` and `offhand run` with a model: a classic app opened by its program's file name showed the window its Start menu name shows, with the person's front window unchanged and no process left, and the model opened it by that name in 3 runs of 3. Not run: drive mode on the person's desktop, where the entry found is opened by its own id list as before; that way in was only read, by a test that finds the entry and opens nothing. Linux opens the apps its menu lists, as before | A G | works | none | none |
| [ ] | An own desktop for background mode, on Windows. The idea is the project owner's (2026-12-18, see Decisions) and comes from none of the projects. Background mode can run its apps on a desktop of their own, which the person's screen is never switched to, so the person's pointer, keyboard focus and front window stay theirs while the agent works. offhand makes the desktop, starts each app on it inside a job that ends the apps when offhand ends, and lists, reads, acts on and captures their windows there. Accessibility actions and `set` work there as on the person's desktop. There, background mode also runs what it refuses on the person's desktop: a click that no accessibility action performs, with any button and double, the wheel at a point, `drag`, `type` and a plain `key`, sent as posted window messages, and `open`. `move`, a key combination (`key ctrl+t`) and a click with a modifier are refused there with `needs_drive`. `open` refuses a Store app and an app that is already running on the person's desktop. It starts a packaged app that its package says is an ordinary desktop program and whose package the setting `own_desktop.packaged_apps` names (Paint alone unless it is changed), and an app that other agents have open on desktops of their own: each gets a copy of its own. A window there is also found by the name `open` took, when its app is listed under another ("Character Map" for `charmap`) and no second name opened that app. A small window on the person's desktop that is never activated shows the agent's window live. offhand never switches the input desktop. It is no sandbox: the apps run in the person's own session and share its clipboard. Built so far: the desktop and its jobs; `open` of a desktop app by its name; listing, reading, the accessibility actions, `set` and the picture of a window there; and the choice of the desktop, by the setting `default_desktop` (`person`, `own` or, for a server, `both`; `person` unless it is changed) and by `--desktop` on `offhand act` and `offhand mcp`. `offhand act` makes the desktop for one run, `offhand mcp` for as long as the server lives. The result of `offhand act` and the first line of the MCP `status` say which desktop a run is on; a dry run, a read-only server and drive mode stay on the person's desktop, and say so when the agent's own was asked for. The watch window is built: while a run is on that desktop, a small window in a corner of the person's main display shows every window of that desktop that can be seen, whoever started its program, each in its place and no further than the edges of that desktop's screen, so that no window far off it shrinks the rest. A line at its top says what it is, names the program in front, inside quotes and with its unusual characters escaped so that no name reads as offhand's own words, and counts the windows that lie off the screen and, when no window can be drawn, the programs that run there. The compositor draws it from the pictures it already keeps of those windows (DWM thumbnails), so offhand copies no pixel, asks the apps for nothing and holds up no line that acts there; every `watch.refresh_millis` (250) it only looks at which windows are there and where. It is never the active window, lets every click through to what is under it, and is in no task switcher, in no picture offhand takes and in no list of windows offhand gives. It is on unless the setting `watch.show` or `--no-watch` on `offhand act` and `offhand mcp` turns it off, and `watch.corner`, `watch.side_pixels` and `watch.on_top` place it. `offhand mcp` makes it at the first `open`, before that batch runs, so a server that opened nothing shows none. A watch window that cannot be made stops no run, but nothing is posted in a run that has none. Whether the person is shown the desktop is asked of the platform at the moment it is said (`shown_to_person`): yes only while the watch window exists, is neither hidden nor minimised, lies on a display, and the thread that serves it runs; it does not say that nothing covers the window or that the person looks at it. The window does not close when another program asks it to, and every look shows it again without activating it when it was hidden, minimised or moved, and makes it again when it was destroyed. The MCP `status` asks each time it is called and says when the window was there and is lost; the result of `offhand act` asks once, when its lines have run, and says when the person was not shown the desktop. Also built: the posted click, `type` and a plain `key`. They run only while the person is shown that desktop: core asks the platform (`shown_to_person`) before the safety gate, so that nobody is asked about a line that cannot run, and again before every post, which is the first of a line, each further part of a long text and each key with each of its repeats; a no is `refused` with nothing more posted, the answer names `watch.show` and `--no-watch`, and a line that stops part way says how much of it was posted. A setting can turn the watch window off, and posted input goes with it: no setting lets it run unseen. A click by number that an accessibility action performs, `set`, `focus` and `open` are not posted input and are as they were. Nothing holds the keyboard there, so `focus #N` hands it to nothing and names the element that the `type` and `key` lines after it go to, until the next `observe`; with none named they are `refused` and say so, and so are they while a menu is open, which would take them in that element's place (see the row below on the windows a window owns). A character, which is `type` and a key that makes one (`key s`, a digit, punctuation), goes only to a text field or a combo box that `set` can write (the list of a page is such a combo box in Chromium, and a letter chooses from it): at any other element it is `refused` before anybody is asked and the answer names `focus #N`, because a window takes a letter for a control that takes no text as the access key of another control and presses it. A key with a name (`enter`, `tab`, an arrow, `f5`) goes to any element. The safety gate judges that element as it judges the focused one on the person's desktop, and a click as in drive mode, before anything is posted. A plain `click #N` is posted only when the element has no accessibility action, a right, a middle or a double one always, at its middle, and `click X,Y` and the wheel of a `scroll X,Y` at the pixel. What is at that middle is read before the person is asked and again right before the post: another element there whose name is a risk word, or one the platform cannot name, is `refused`, and so are a middle that another window covers and a window that a dialog of its app has disabled. A text field stands there for the text it holds. Chromium answers from its last look first, so it is asked until its answer has stayed the same for 200 ms, which costs a click about 280 ms and no other app anything. The second click of a double click is a post of its own, and before it, as before the release of a drag, the app is given 100 ms and the point, a pixel too, is judged once more. The wheel over a closed list, where a notch chose the next option, is `refused` and names `set`. A `drag` is judged at both ends with one question and posted in steps, each behind the checks of a click, and its button is let go however it ends: the stop key, a lost watch window, an opened menu, another thing at its end or an error in the middle of it posts the release at a point no display shows, so nothing is dropped, to the window the button went down in, also when that one has left the session's window. This mouse ran, in tests run by hand with no watch window, on Windows Forms controls, Character Map, a WPF window and pages in Edge; what does nothing there is in the open questions. A click or a key with a modifier, a `scroll` that names nothing, a `drag` from one window to another and `move` are `needs_drive` there, before anybody is asked and with nothing posted. The stop key is looked at between the parts of a long text and between the keys of a `key` line. A part of a text ends after a tab or a line break, and what follows is judged again as a `type` line of its own before it is posted, as in drive mode. Windows does not keep desktops apart for posted messages, so the checks on the window are the whole protection: a click goes only where the session's window shows, or a window it owns (see the row below on the windows a window owns), and text and keys only to a window that is one of those or inside it; the session's window is on the list of the agent's own desktop, and a window it owns is one Windows reports as owned by it at that moment. Text and keys go to the window that is the element itself. An element of a web page that Chromium draws in the session's window is asked to take the keyboard before every post and gets its keys through that window only once it reads as having it, `refused` when it does not (run on Edge 159). Only a page at an address whose scheme and host `open` goes to unasked (`safety.open_schemes`) gets keys, so a browser's own pages, its developer tools, whose console ran typed text as script in the page beside it, and a file are `unsupported`; and only a page the session's window lists, so a tab that went to the background is `refused`; an element that any other parent window draws, as in WPF or a browser's own address bar, is `unsupported`, and so is a click on a window's frame, but for an item of a classic menu bar, whose menu the click opens (see the row below on the windows a window owns). Nothing is posted while the app's thread takes Ctrl, Alt, Shift or Win as held: in 8 of 120 starts of Edge the page had taken the first text as typed with Ctrl. A line is done when Windows has queued its messages; the app may ignore them, and the next `observe` is what shows what a text did. A picture of a display and real input are `unsupported` there, and so is `open` of a folder, a file or an address that is not a web address, before anybody is asked. Ran on Windows 11 Pro (10.0.26300) with Character Map as the only app and the owner at work on the machine. In desktop tests that are run by hand and hold the person's window in front to what it was: Character Map was listed on its desktop and not among the person's windows; its tree was read (27 elements in 40 to 89 ms); `set`, a press, a toggle, expand, a scroll, select and collapse took effect through the platform; a picture of its window held real content (57 ms); offhand's question opened on the person's desktop and closed itself; two made-up presses of the stop key, watched from the person's desktop, stopped a session there. When the platform was dropped, Character Map ended and the desktop was gone 95 and 119 ms later (2 runs); when the program that held the desktop was killed instead, they were gone 104 to 212 ms later (8 of 8 runs). Those tests fail when the person changes windows while one runs, which happened in one run of five; no window of offhand's or of Character Map's came to the front in it. Posted input, in tests of the same kind that also hold the person's keyboard focus to what it was, read every 3 ms, three runs of each: `type` of 15 characters with an accented letter, an Arabic one and an emoji was read back exactly (13 to 15 ms for the line), and `key backspace` removed one character (3 to 4 ms); a click on the character grid, which has no accessibility action and no element for a character, chose a character by the grid's number (10 to 12 ms) and by a pixel of the picture (7 to 9 ms); `key shift+a`, `key ctrl+a`, a click with a modifier and `move` were answered `needs_drive` and changed neither the field nor the chosen character; 200 characters were read back whole 0.19 s after their line began and 2 000 after 5 to 6 s, none lost. 10 000 characters into that field, which slows as it fills, ended `io` after 6 200 when UI Automation stopped answering for it (1 run). Through `offhand mcp --mode background --desktop own`: `open "Character Map"` ran, `observe` read the window by its app, a batch of `set`, `click` and `toggle` by number changed it (the next snapshot held the value and the checked box); `type` with no `focus` line before it was `refused`, `focus` and `type` put a text into the field that the next `observe` read back, a click on the grid, whose name a scratch config made a risk word, opened offhand's question on the person's desktop and was `needs_confirm` when nobody answered in 2.5 s, with the chosen character unchanged, and `key ctrl+a` was `needs_drive`; with the Select button named by `focus`, `type "s"` and `key s` were `refused`, the field and the chosen character stayed as they were, and after an `open` that was refused `observe` said that no window belongs to the app. With `--no-watch` (once, after the rule that posted input needs the watch window): `open` and `observe` ran, `status` said that the person is not shown the desktop, `focus` and `type` were `refused` with the message that names `watch.show` and `--no-watch`, a click on that grid was refused the same way with no question opened, `set` ran, and the next `observe` held the text `set` wrote and the chosen character unchanged; without `--no-watch` the same `focus` and `type` put the text into the field. In a desktop test run by hand three times, a desk with no watch window refused `type`, `key backspace` and a click on the grid and changed nothing, and once the watch window was shown the same lines typed and chose a character; every other test of posted input now shows the watch window, and the person's front window and keyboard focus were the same in every look. Through `offhand act --mode background --desktop own`: `open "Character Map"` and a `wait` ran, and `open` of a folder was answered `unsupported`. The watch window, in nine desktop tests run by hand three times each (27 of 27 passed): it was on the person's desktop 3 to 8 ms after it was asked for, with the styles that keep it from being activated, in the corner asked for and inside the display; the person's front window and the window that has their keyboard were the same before, during and after, the front window in 4,000 to 6,300 looks over 2 s a run while Character Map changed; the person's list of windows did not hold it and reading it was `refused`; Windows, asked, said it is kept out of captures, a picture of the display did not hold it, and held it (about 10,470 colours) once the test itself let it into pictures; text set in Character Map's field showed in it with no call from offhand (457 pixels, seen 300 to 397 ms later by a test that takes a picture of the display for each look); when Character Map's window grew it was laid out again; a request to close it, posted by the test, left it, hidden by the test it was back about 700 ms later and minimised about 1 s later (looks 1 s apart), and the platform answered that the person was not shown the desktop in between and that they were after; a Character Map that the test started on that desktop outside offhand's job was drawn like one offhand started; of a Character Map moved half over the edge of the screen the part on the screen was drawn, the same to the pixel as that part of the whole window, and one moved to 30000, 30000 was not drawn and was counted in the top line; it was gone when the drop of the platform returned (2 to 5 ms) and 5 to 6 ms after the program that held it was killed. The offhand process used no processor time its own clock shows (under 1 % of one core) while the app shown was idle, and with the app changing ten times a second 9 to 15 % with the watch window and 10 to 13 % without it, which is the cost of the changes: one run of six showed 6 points more with the window and the others no difference. Through the binary (before the second round of changes, not run again after it): `offhand act --mode background --desktop own` showed it for the run and `offhand mcp --mode background --desktop own` for as long as the server lived, `status` said so, and `--no-watch` and `watch.show = false` each left it out, with the person's front window the same throughout. Not run: any app but Character Map, a second display, a scaled display, and what the open questions list; the limits known so far are there too. `open` of an `http` or `https` address, judged by `safety.open_schemes` as anywhere, starts there the first installed browser the `[browser]` settings name, on a profile folder of offhand's own that one session has at a time: `browser` under offhand's data folder (`browser.profile`), kept with the agent's own sign-ins unless `browser.keep_profile` is off, for the first session that starts a browser, and for each other at work meanwhile a spare beside it (`browser-2` and so on, `browser.max_profiles` (8) in all), empty when it gets it and emptied when it ends, and with the flags that keep it without the person's account, also beside a browser of the person's or of another agent that runs on another profile, and the page is read and acted on like any window: run with Edge 159 and example.com through the platform and through `offhand mcp`, with Edge open on the person's desktop, with no other browser, and by four agents at once, each on a page of its own. A browser opened by its name starts there on that same folder and never on the profile its Start menu entry names, only `msedge.exe`, `chrome.exe` and `brave.exe` are started on it whatever `browser.apps` says, the folder is one offhand made and the browser is told it by the path Windows has for it, a start that leaves nothing in the folder ends the desktop's apps, and `browser.flags` takes only the six flags that change how the window is shown | – | works | – | – |
| [ ] | The same on Linux X11, also the owner's idea: background mode runs its apps on a nested or virtual X server that offhand finds installed and does not ship (Xephyr draws the server in a window, Xvfb draws it nowhere). That server has its own pointer and focus, and XTEST there is real input, so `move`, `drag`, `type` and key combinations work there. From documentation, not run. Wayland has no equal short of a nested compositor. macOS has no second pointer or focus: there background mode stays as it is, and no such row is planned for it | – | – | none | – |
| [ ] | One server on both desktops: `offhand mcp --desktop both`, or the setting `default_desktop = "both"`. It is there since an agent on a desktop of its own took an app its person had open to be out of reach (2026-12-23). The server has a session on each, the person's desktop in the server's mode and the agent's own in background mode, and what may be done stays with each. `observe` finds a window on either, the agent's own first, and says on which it is and whether the other has one too; its argument `desktop` picks one. `act` goes to the desktop its snapshot came from: odd numbers are the person's, even ones and 0 the agent's. So `open` with 0 opens on the agent's own desktop, and with a number of the person's on theirs, which only auto and drive mode do. An app that was opened on the agent's own desktop and shows no window yet is not looked for on the person's unless `desktop` says so. The two are one agent of the list, `limits.session_lines` counts the lines of both together, and a stop of any kind stops both. The tool `stop` holds from the moment it is read, whatever the server waits for, and no line of a call from before it runs after a `resume`, not even on the person's yes. One that hangs, breaks down or cannot be made, as on Linux, does not hold up the other, and is sent no line while it does not answer. Every other command refuses `both`, and a dry run or a read-only server stays on the person's desktop and says so. A server on the agent's own desktop alone says when the person has the app open that was asked for, from the list of windows and with no title. Windows 11, with a second hidden desktop in the person's place: a script set a text in a Character Map on each through one `offhand mcp`, and `offhand stop 1` stopped both. Not run: a real harness, a server on the desktop a person works at | – | works | – | – |
| [ ] | A session's window with the windows it owns: a menu it has open and a dialog its app opened from it are read with the window and acted on while they are open. Core asks the platform which windows the session's window owns (`Platform::owned`; none by default, so a platform that does not answer reads and acts as before). Their elements come first in the snapshot, numbered in one sequence with the window's own, each window's under a line that says a menu, a dialog or another window is in front of the window, and the window's own follow under `the window behind it:`; with none open the snapshot is what it was. A line on such an element passes the same checks as any other, and on the agent's own desktop its posted click, text and keys go to that owned window and to no other. Windows: a window is owned when it is a visible top-level window of the same process whose owners, as Windows reports each, lead to the session's window, or a menu with no owner that Windows says is open for it, as after a right click, read at every look and again at every use. On the agent's own desktop a plain `click` on an item of a classic menu bar opens its menu with a posted system command, and a `click` on an item of the open menu is posted to the menu's window, since the accessibility actions of both open and choose nothing there. An open menu takes every key and every click of its app, whichever window and element they were sent to, so while one is open `type`, `key` and the mouse, posted or made with the pointer, are `refused` for anything but an item of that menu, on either desktop, before the person is asked and again before each post, and so is a posted drag on the menu itself, whose release would choose an item; an accessibility action still acts on the element it names. An owned window with no title bar that holds an element with the role of a menu is one the app draws itself, as Windows Forms and Edge do: Windows reports no menu then, so `type` and `key` are `refused` while it shows, all but `key escape`, which closes it. `collapse` on the own line of a menu Windows knows closes it and chooses nothing. No key goes to an open menu, and no posted key to a web page that an owned window shows. Ran on the agent's own desktop, on a menu of System Information, the dialog it opens and that dialog's button, and on the dialog a button of Remote Desktop Connection opens. Not run: the person's desktop, drive mode, a menu inside a dialog, a menu of a menu, a browser's popups. In drive mode a click on an element of the window that one of these covers is `refused`. Linux: a window is owned when the same process made both and `WM_TRANSIENT_FOR` leads from it to the session's window, past windows of that process alone; it is then not listed by `offhand windows`, and the session's window counts as in front while it has the keyboard, which `type` and `key` go to. The menus of GTK apps are in the tree of their window. A drop-down list that is a window of its own (`_NET_WM_WINDOW_TYPE_COMBO`, as in LibreOffice's dialogs) is owned too when its app has a frame for it, and has the keyboard while its app says it is active. LibreOffice does not tell what such a field holds. In drive mode `set` opens it with a click, goes through it page by page and clicks the option of that name (seen with 61 options); on Windows that was not run. A dialog of another program, as a desktop portal's file chooser, stays a window of its own. macOS: not built | A F G | works | works | none |
| [ ] | Several windows in one session, so that one agent takes a task from one app to another, and a list of its windows over MCP. In an `offhand mcp` server an `observe` that names another window goes to it, and one that names a window the session has goes back. `act` runs in the current window alone, for the number of its latest snapshot; an older number, of whatever window, is `stale_ref` and the message names the current one. Nothing that was read or named in a window goes along to another or is there on the way back. The mode, the stop, the pause, the count of lines and the answer about real input are the session's. Each window is claimed in the list of the agents before the first line that acts on it, and freed when it has closed; `status` and `offhand agents` list them. An app that `open` brings is one more window. `limits.session_windows`, 8 by default, bounds how many there are at a time, and `offhand run` and `offhand act` keep one. With `--desktop both` each desktop has its own. Windows 11: one session on a hidden desktop copied a text from one Character Map to another and back. Not run: drive and auto mode with real input in two windows, a real harness | A | works | compiles | none |
| [ ] | Clipboard get, set and clear | A | none | none | none |
| [ ] | Eased pointer travel with a speed setting. With `drive.pointer_speed` above 0 (screen points per second, 100 to 20 000; 0, the default, jumps as before), a drive line's pointer move travels from where the pointer is to its target along a straight way eased at both ends (smoothstep), in whole screen points, with no step in place and the last step on the target exactly. Each step is a pointer move that core lays out and posts as it posts any event, so before each one the stop key and the person's own input are looked at, the window must still be in front and hold the line's points, and the step must lie inside the window as it is listed then; a drag stopped on its way lets the button go. Where the platform can say which window shows at a point, the session's window must also be the one that shows at each step on the way, by the rule a point a line names follows (see Raw coordinates under Safety and control): a step another window covers is `refused`, no step on the cover or past it is posted, and a drag lets the button go before the cover. A platform that cannot say leaves the rectangle to decide, as for a named point; Windows can say and Linux cannot. The end of a way is the place the line names and is checked as that place is with no speed: a named point is asked about, the middle of an element is not. A way's time is cut into equal parts of at most 10 ms, or into one part for each point of its longer side where that is fewer (14.1 ms a part on a diagonal at speed 100), and no way takes longer than 1 s (100 steps): constants, not settings, so a slow speed on a long way holds no line for long. A step is due at the end of each part, and one that would fall on the point before it is not posted, so where a way eases two steps can be several parts apart. The longest wait before a step is 84.9 ms, six parts, at the end of a diagonal of 68 to 70 points at speed 100; core's tests find no longer one over every way of up to 150 points a side and a sample of longer ones up to 6,000 points, at six speeds from 100 to 20 000. That wait is slept in one piece, so a stop key or an input of the person's own that comes during it ends the line at the next step, up to 84.9 ms later: longer than the 10 ms between two looks of the stop key's watch, and than the 50 ms a `wait` line sleeps between two looks. The pointer travels only inside the session's window: from a place outside it, or where the platform cannot say where the pointer is (`Platform::pointer`), it jumps. Linux implements `Platform::pointer` (a `QueryPointer` on the root window, in screen coordinates, bounded by `limits.request_millis`, keeping nothing); Windows does not yet, so there the first move of a line jumps and only a drag's second move eases; the fake platform reads the pointer. A line that moves no pointer, as `type` and `key`, is laid out as with no speed, and neither the windows nor the pointer are read for it. All of it is in core and none of it in a platform crate. Core's tests of it run on the fake platform and passed on Windows and on Linux (WSL). On Linux, under Xvfb (Arch Linux, openbox, GTK 3.24.52, at-spi2-core 2.62.2) with a stand-in GTK 3 window of ours: the platform answered where an XTEST move had put the pointer (4 of 4 places), and through `offhand act --mode drive` with `drive.pointer_speed = 1000` a `move #N` from the middle of one button to the middle of the next, 200 points, was seen by the window's own connection to the server as 29 to 33 positions and ended on the target (10 runs of 10); with the setting at 0 the same line was one position. The batch ended with its one line done and no stop or pause, so the eased steps are not taken for the person's input. The stop key was not pressed during a way, and the way was not run on a desktop with a person's pointer. Nothing of it ran on Windows or macOS: no drive line was run through the binary with the setting above 0 there. macOS: nobody built or ran it; CI builds core there | G D | compiles | works | compiles |

### Guide mode and overlay

| Feature | From |
| --- | --- |
| guide mode: answers, points and draws; refuses every acting command | F G |
| Drawings: circle, arrow, box, highlight, note, freehand line, clear; optional color | G F D |
| Click-through overlay, excluded from offhand's own screenshots | D |
| Cursor badge that shows where the next action will land | F G A |
| Status pill: idle, listening, thinking, working, paused, error, done; Stop and Confirm buttons | D F |
| MCP tool `annotate` | D |

### App

| Feature | From |
| --- | --- |
| `offhand-panel`, the first window of the app: every agent in the person's list (`agents.folder`) with its client, window, desktop, state and time, a Stop for each and one for all. In `app`, it uses only `offhand agents` and `offhand stop`. Run against real agents on Windows 11 on a hidden desktop; on Linux nobody has run it. Not in a release yet: its archive must carry the notices of the libraries it is built from | A |
| Tray or menu-bar app: ask field, mode switch, running task, Stop. The tray, the settings window and the onboarding are built with Slint in a crate of their own, a program that reaches offhand only through the TOML config file and the `offhand` CLI (see Decisions) | G F P |
| Settings window and first-run onboarding with a no-key dry run. The window reads and writes the same TOML config file, which stays the one source of truth, so the CLI and the MCP server work with no window and a technical user can still edit the file. Every setting is reachable from the window, and the defaults work with no setting changed | G F |
| First run finds the person's harness: offhand looks for the installed harnesses it can print an entry for (the ones `offhand mcp --print-config` covers) and offers to connect to one it found, by showing or writing its MCP entry. Nothing outside offhand's own config is written without the person's yes. With none found it says so, and how to add one | – |
| Install and run with nothing changed: right after install, with no config file, the app runs `offhand doctor` by itself on its first start, and the window shows their result in plain words with the fix for each problem | F D A |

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

| Done | Feature | From | Win | Linux | macOS |
| --- | --- | --- | --- | --- | --- |
| [x] | Agent skill file shipped in the binary: `offhand skill`. The command prints the file `crates/offhand/skill/SKILL.md`, which is built into the binary, byte for byte, and ends with 0. It reads no screen and no config file and writes no file: a person redirects it to where their agent keeps its skills. It takes no option: `--json`, like any other argument, is `invalid_args` with exit code 2, since what it prints is the file itself and no result to wrap. The file is an agent skill, YAML front matter with `name` and `description` and then Markdown, in ASCII with the same line endings on every system (`.gitattributes` holds it to LF), so every build prints the same bytes. It teaches an agent that has never seen offhand the loop of looking and acting, the MCP server and the command line and when to use which, the three modes, the agent's own desktop, each command line of the grammar, what the agent meets of the safety rules, and each stable error code with what to do next; it states no support per system and points at `offhand doctor`. Tests hold it to the binary it ships in: every command line it shows parses with core's parser and every command of the grammar is shown; the error codes it lists are core's stable codes, all of them and no other; every run of `offhand` and every option it shows is one the argument parser takes; it has its front matter and stays under 300 lines and 16 KiB; and the built binary prints the file exactly. Windows: those tests ran, and by hand the output redirected in Git Bash, in `cmd` and in PowerShell 7 was the file byte for byte, while Windows PowerShell 5.1 wrote it as UTF-16, which `README.md` says. Linux: the same tests ran in WSL Ubuntu with no display named, and by hand the binary built there printed the file byte for byte. macOS: CI runs the same tests. What the file says that no test holds (what each mode performs, the tools of the server and their arguments, the safety behaviour, the meaning of each error code) was read from the code when it was written and can drift. Not run: an agent that loaded the file and worked from it | A D | works | works | compiles |
| [ ] | MCP `--read-only`: only tools that change nothing. `offhand mcp --read-only` lists `observe` and `status` and no other tool, in each of the three protocol revisions (2026-07-28, 2025-11-25, 2025-06-18); `act`, `stop`, `resume` and `unpause` are answered as an unknown tool, with a message that the server is read-only. Its session is a dry run whatever mode the config file names; beside `--mode background` or `--mode drive` the flag is refused with exit code 2; the first line of `status` says the server is read-only; and `--print-config --read-only` prints entries that carry the flag. Windows: tests that start the built binary saw each of these, and none of them reads a window. `observe` through a read-only server, and a batch that reached its session and performed nothing, ran on the fake platform only. Not run: a read-only server against a real window, a harness connected to one. Linux and macOS: CI runs the same tests | A | works | compiles | compiles |
| [ ] | Named sessions | A | none | none | none |
| [ ] | After a batch, report the elements that changed instead of a full snapshot. The MCP tool `act` lists only the elements that are new when the window is longer than `limits.act_window_chars` and they are not; they are told by what their lines say, so one that only moved is not named, and an identity that outlives a snapshot is still to come | – | works | compiles | compiles |
| [ ] | Per-step timing log (observe, transport, inference, dispatch, app response) as local JSONL, and `offhand replay`. `offhand run` appends to the file `timing.file` names (`timing.jsonl`, taken from the config file's folder when relative) while `timing.log` is on; it is off unless a person turns it on, since offhand writes no file that was not asked for and nothing bounds the log's growth. A run writes a `start` record (format 1, mode, desktop, model), one `step` record for each reply and an `end` record, one JSON object per line, each with the run's mark (its start time and process id) so runs that share the file stay apart. A step holds what became of the reply, the names of the commands it sent, how many ran, the stable code it stopped at, what the look after the lines saw and what the look after a `done` found, and five times in microseconds, measured in core on the session's clock: `observe` (the look the model was shown), `transport` and `inference` (the model's reply; the scripted model is in the process, so its `transport` is null, absent and not zero, and its `inference` is the read of its next reply), `dispatch` (the lines through the session) and `response` (the session's look for a change after them). A part that did not happen is null. The `end` record holds the run's end state, its steps and the last look that no step used, so every look is counted once. No record holds text of the screen, the model, the task or the lines, and a test finds no password value, typed text or model words in the file. A log that cannot be opened ends the run with `io` before a screen is read; a record that cannot be written stops no run and is reported once it ends. `offhand replay FILE` prints each run's steps and times as text or `--json`, reads no config, screen or window and acts on nothing; a line that is not a record refuses the file with `invalid_args` and its line number. The record format and both outputs are golden-tested. Linux: ran on the fake platform only, in the tests of core and the binary, and `offhand replay` through the built binary; no `offhand run` on a real window wrote a log. Windows: an `offhand run` on a Character Map wrote a log and `offhand replay` printed its steps. macOS: not built or run yet. The HTTP model leaves `transport` null as well: its one request is answered whole, so the way to the model and the model's own time cannot be told apart, as they could be for a reply that streams | F A | works | compiles | none |
| [x] | `offhand run --dry-run` against a scripted offline model, for demos and tests. Built as `offhand run "task" --script <file>`; there is no `--dry-run` flag, since a dry run is `--mode dry-run` and the default as on `offhand act`, and the script also drives a real mode. The script is a text file of the model's replies, one for each turn, with a line that holds only `---` between two; each reply is given as it is written, an empty one included. When the task has not ended and the script has no reply left, the run ends and says that the script ran out and how many replies it held. The scripted model is in core beside the loop, so a test and the binary use the same one, and it reads a text and opens nothing; the binary reads the file. Without `--script` the model is the harness the config file names (see the harness row under Brain), and with neither `offhand run` answers `unsupported`, says that no model is set up yet and names `--script`, before it reads a screen. Windows: tests that start the built binary saw that answer, and a script that is not there answered `io`; two scripts ran by hand in background mode on the agent's own desktop (see `offhand run` under Brain). A dry run that read a window ran on the fake platform only. Linux and macOS: the tests that read no window | F | works | compiles | compiles |

## v3: on demand

### Brain and perception

| Feature | From |
| --- | --- |
| Live realtime mode: one model hears, sees and acts; talking over it stops voice and actions | F D |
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
| Task history | F |
| Spoken replies with on-device speech | G F |

## Not planned

Mascot, hosted-service client, bundled model, auto-updater, sandboxes.

## Open questions

- Several agents, limits of the list they share:
  - Agents with another `agents.folder`, and offhand before this list, do
    not see each other.
  - A program that may write to the person's files can delete the file that
    asks an idle agent to stop. If another agent has taken its window by
    then, both could act on it.
  - `offhand act` holds its window for its one command only, and a stop of
    it ends that run and no later one.
  - The list shows the windows an agent has, not who holds the claims, so
    two agents can show the same one.
  - A dialog whose owner was hidden when the windows were listed may not
    count as that window's.
  - `offhand stop` reads the config file for the folder, so a broken one
    makes it fail. The stop key still works.
  - A claim outlives its window until the agent's next `observe` or
    `status`, and with one window to a session until that ends. When the
    system gives the handle to a new window before that, an idle agent that
    never acted on it keeps others off it.
  - The stop key is read from the system, so an agent in drive mode that
    posts Esc twice stops every other agent too.
  - Deleting the folder while agents work lets a second claim on a window
    through, and `offhand agents` and `offhand stop` no longer find those
    that were in it.
  - `open` of an address needs no claim, so on the person's desktop its page
    can open in a browser window that another agent works.
  - Unix: only the folder of the list is looked at for who can write to it,
    and not the folders above it.
- `key ctrl+v` and `key shift+insert` into a password field paste text the agent put on the clipboard, and are judged as before: they run unasked. Whether they should ask like `type` has not been ruled on.
- Linux background `focus` on a text field takes the X PRIMARY selection, as GTK selects the text. The project owner has not ruled on whether background mode should refuse it for that reason.
- Linux `open` starts the program and does no more. What is so, and is not
  built around:
  - A program that ends at once with a failure is reported as opened:
    through `offhand act --mode drive` under Xvfb, `open` of an entry whose
    `Exec` is `/usr/bin/false` answered as a line that ran. offhand does
    not wait to see whether the program stays.
  - The program gets offhand's whole environment. It also gets every open
    file that offhand was itself handed without close-on-exec: in a test
    run under WSL the started script held descriptor 7 (`/dev/ptmx`),
    which the test process had from whatever started it. A file offhand
    opens itself is not passed on. Closing the others takes a call between
    fork and exec that std does not offer, so it needs `unsafe` and a
    crate for system calls.
  - `limits.request_millis` bounds the wait and not the start. By reading
    and not by a run of ours: after `io` at the limit the thread that reads
    the files lives on, and when a file that was stuck answers, it goes on
    to start the program. The error says that what was asked for may still
    open.
- Linux typing: a character no key of the active layout group gives goes through a spare key that is lent its keysym, since X sends a key and not a character, and an app reads what a key gives only when it gets to the press. The key stays lent until `drive.type_settle_millis` has passed since a lent key was last pressed, and then until an event that is not text or the end of the batch (see Actions), so the wait after a character does not decide whether a slow app reads it. Two ways to misread are left: an app as many lent characters behind as the layout has spare keys reads a later character for an earlier press; and an app further behind than the settle time when the batch ends reads nothing for a press whose key was given back. The first was seen once in 20 runs while a key given back was still the next one lent: the GTK demo read the press of the key its test changes the group with after typing had lent that key `h`, and showed `h` twice. A give-back waits for the settle time since the review of PR 77: before it, a verifier's reader 10 ms late read only the `a` of `aλé` where the batch ended or a `key` line followed, and with 12 busy loops on 12 cores a GTK field lost characters of `café λ ع` at the batch end in 2 of 20 runs. The settle time's default comes from two runs under Xvfb. With 12 busy loops on 12 cores, `type "café λ ع"` as a batch of its own into the GTK demo's field lost its last character in 3 of 120 runs with the setting at 0, and none in 120 runs each at 10, 25 and 50 ms, nor in 20 each at 100 and 200 ms. The tests' reader, which gets to each press 40 ms late and reads one after another, read only `a` of `aλé` at a batch end with the setting at 0, 25 and 50 ms, `aλ` at 75 and 100 ms, and all three at 125, 150 and 200 ms, five runs each with no load. So the default is 200 ms: the loaded GTK field needed under 10 ms, that reader 125 ms, and 200 leaves room for one a little slower, at the cost of up to 200 ms where a batch ends on a lent character. Whether an app on a real desktop falls further behind than that is not known; the setting goes up to 5000. The letters of a Greek or Arabic layout have older keysyms that are not read back, so with `us,ara` an Arabic letter goes through a spare key in either group. A third or fourth layout group is refused, since the core protocol does not say what a key gives there; typing through one would take the keyboard extension's own requests. The group is read before each character and not at its press: one that changes between the two types a wrong character. A stop key that is also a typed key: the watch looks at the keyboard every 10 ms and not while offhand has that key down, and a press that begins shortly before offhand types on that key can be missed whole, not only one that begins and ends inside the tap. In a verifier's run, a press by another client that was held 60 ms was seen by the watch in 3 of 40 tries when it began 0 µs before offhand typed on that key, in 11 when it began 2 ms before, in 23 at 5 ms and in 39 at 9 ms. The default stop key, Esc, is not affected, as no character is typed on it. A mark left by a killed offhand stays while another process has its id, and until an offhand starts a batch on that display. A modifier held, or Caps Lock on a letter, refuses the character; whether offhand should instead lift Caps Lock for the line is not settled. Not tried: a toolkit other than GTK 3, an app slower than the GTK demo under load, a real desktop's layout and its spare keys, an input method.
- macOS stays at `compiles` until someone with a Mac runs it.
- Do each vendor's terms allow a third-party app to spawn their CLI on a
  subscription? Not answered. The first slice of the spawned-harness path is
  built without the answer, for Claude Code alone, and it is off unless the
  person names the harness in the config file (see the harness row under
  Brain). Answer before a release ships it, and before a second harness.
- Which harnesses speak ACP today?
- The config file chooses where the window's text goes, and the agent that
  offhand serves can edit that file. `harness.name` picks the person's
  `claude` or `codex` program, which sends the text to that vendor on the
  account the program is signed in to; `openai-compatible` with
  `harness.base_url` picks any `https` host, and the key in the variable
  `harness.key_env` names goes to that host. Nothing asks the person at
  either change: the next `offhand run` with no `--script` sends. What
  bounds it today: `https` or this computer itself, one host with no
  redirect and no proxy, a key that is never in the file and whose
  variable begins with `OFFHAND_`, so that no other secret of the
  environment can be named, and that the agent which edits the file is
  the one that already reads the screen through offhand. Not built: a question in
  offhand's own confirmation window, which only a person at the machine
  can answer, the first time a run would send to a host, or start a
  harness, that the person has not said yes to before. It needs a record
  of those answers that an agent cannot write, and a dry run, which asks
  nobody, would have to ask too. The project's owner decides.
- In the Linux confirmation dialog a person has clicked Yes once, under
  XWayland on Hyprland, asked through the platform. Nobody has clicked No,
  and no line that the gate stopped has run after a person's yes through
  `offhand act` or `offhand mcp`.
- The Linux confirmation dialog cannot tell a program on the same X display
  that posts through XTEST naming a real device from that device: X gives
  no way, so such a program answers as the person. It can press any button
  on the screen itself, so the question was never a barrier to it; the
  barrier is for a caller that has only offhand's tools. This is the limit
  of X11 and stays unless X offers a way.
- The mark that keeps the Linux confirmation dialog out of the window list
  (`_OFFHAND_CONFIRM` on a window whose `_NET_WM_PID` names a process of
  offhand's program name) can be set by another program on its own window,
  with a process id it does not own: that window is then not listed, so no
  handle names it and nothing reads or acts on it. Tried (`linux_point_cover.rs`): such a
  window, managed and listed nowhere, laid over the session's window,
  makes a click on the point under it `refused`, since the point is judged by
  the X server's stack and not by the list. Closing the hole of the mark itself means asking the X server who owns the window (the X-Resource
  extension), which is not built.
- Risk words ship in English and Arabic only: a button in any other language
  is asked about when `safety.risk_words` names it. Of Arabic the forms in
  the list are matched, not every form of the verb, and a word that a
  harmless button is as often called (`سحب`, to withdraw and to draw a
  sample; `مسح`, to erase and to scan) counts in a longer phrase only. A
  label written in look-alike letters (full-width, Cyrillic, Arabic
  presentation forms) is not matched: that needs NFKC, whose Unicode table
  is a dependency or a vendored one. A field for card details whose name the
  app does not give is not known as one.
- The gate judges the element a command acts on, and for a drag the element
  at each end. `set` on a risky control passes unless the control is a
  password field or one for card details, and `focus` on one passes
  unchecked. `offhand mcp` calls the executor, so on Windows `set` and
  `focus` are reachable this way.
- `offhand run`, the loop's first slice (its rows under Brain say what is
  built). Still open:
  - What the model is shown has met one real model, in three runs of one
    task (see the harness row under Brain): every reply was command lines or
    `done` in one code fence. The wording that asks it again or tells it
    that the window changed under its `done` has met none. Whether another
    model keeps to command lines alone, or needs `done` to be told apart
    from talk some other way, is not known.
  - A model that sends the same line again and again is not stopped before
    `run.max_steps`: a line that ran counts as progress, whether or not the
    window changed after it. One run sent the same `set` line 28 times.
  - A text field of Character Map reads with `\r` after its value
    (`"hello\r"`), and the model took that for text still to put right. The
    loop shows a value as the platform gives it.
  - Each turn shows the model the whole snapshot again, and of earlier turns
    the lines of its last ten replies and what its last reply came to. The
    cost in tokens per step is not measured.
  - `done` is checked by reading the window twice and comparing the text. A
    window that changes by itself (a clock, a progress bar) never reads the
    same twice, and such a task ends only at `run.max_steps`.
  - What `done` proves: that the model said it of a window that was read,
    and that a fresh look read that window again as the same text, within
    the limits of a look (`limits.snapshot_elements`,
    `limits.snapshot_text_chars`). What it does not prove: that the window
    shows the task done, which stays the model's word; that a change past
    those limits did not happen; or that an app that ignored a posted line
    did what was asked. A run that ends `done` says that the model said so
    of a window that held, and no more.
  - One run has no bound in time. `run.max_steps` bounds the replies and
    `limits.session_lines` the lines, and a `wait` line may pause
    `limits.wait_millis`: at the defaults 500 `wait` lines of 10 seconds
    can run, about 83 minutes, before the model's own time is counted.
    The stop key ends it at any moment.
  - A person who says yes each time can be asked up to 500 questions in one
    run at the defaults, one for each line `limits.session_lines` allows,
    as an MCP client can ask in one session. A run asks about one line once,
    and a no or no answer ends it.
  - The `Model` trait has three shipped implementations: `Scripted`, the
    person's harness and the HTTP endpoint.
  - The text prints each step as it happens, a change to the binary alone:
    the loop already handed each step over when it was known. `--json`
    still prints one result at the end, so a harness that reads JSON sees
    nothing of a long run until it ends; JSON lines per step are not built.
    A step that cannot be written (a closed output) does not stop the run.
    This ran against the fake platform on Linux only.
  - Decided here, for the owner to overrule: the words `done` and `fail`;
    that every reply counts as a step, one that is asked again included; that
    a line the person does not approve ends the run instead of being told to
    the model; that the text prints each step as it happens and `--json`
    one result at the end; that the size of the script file has no limit; and that
    `offhand run` has no `--no-watch`, so the `watch.show` setting alone
    turns the watch window off there.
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
    stay drive-only on the person's desktop.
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
    nothing (0 of 5). A batch now says when it saw no change; that has not
    been run against this radio button.
  - Whether the window is in front is read once, then the action runs.
- Windows, the agent's own desktop (v2; a first part is built, and its row
  under "Actions and windows" says which and what ran): on 2026-12-18 a
  trial ran offhand's own reading, acting and capture code on a desktop made
  with `CreateDesktopW`, on Windows 11 Pro (10.0.26300), with Character Map
  as the app and the owner at work on the machine. `SwitchDesktop` was
  never called, by rule. What it found, and what is still open:
  - Listing: the window is listed from a thread or a process on that
    desktop, and offhand's listing from the person's desktop does not see
    it. Reading across desktops works only while the process holds a
    handle to the desktop.
  - Reading: 27 elements in 51 to 75 ms, the medians of three runs of 10
    reads; the same app on the person's desktop read in 67 to 90 ms.
  - Accessibility actions (press, set a value, toggle a check box, expand,
    select 1 of 162 list items) took effect in 1 to 2.5 ms. In two runs of
    30 s, with a watcher looking every 3 ms, the person's front window and
    focus changed 0 times.
  - Focus: offhand's `focus` was refused by its own rule, as no window is
    ever in front there. Focus set through UI Automation worked and took
    2.0 s; a posted click focused at once. Since then `focus` there asks
    nothing of the app: it names the element `type` and `key` go to.
  - Capture: a picture of a window (`PrintWindow`) held real content, in
    16.5 to 36.5 ms (medians of 20 frames). A capture of the whole display
    from that desktop was denied.
  - Input: `SendInput` from a process on that desktop is refused (error 5)
    and nothing arrives on either desktop. Posted window messages arrive:
    characters, plain keys and clicks took effect. A posted drag selected
    text in a standard edit field and failed on a rich edit field and on a
    title bar. The desktop has no pointer and no front window, and each
    thread has its own focus.
  - Window control: move, resize, minimise, restore and close worked. An
    app started by a process that lives on that desktop lands there
    (`open` took 0.8 and 1.3 s); started from a thread that only joined
    the desktop, it landed on the person's desktop.
  - Limits seen: Calculator, a packaged app, opened on the person's
    desktop, in front. An app that allows one instance sees the instance
    on the person's desktop and cannot adopt its window. The clipboard is
    shared between the desktops. Without a job object, apps keep running
    unseen after offhand exits; in a job that ends its processes when it
    closes, they end.
  - Watching: a window on the person's desktop that is never activated
    showed the agent's window live, as a DWM thumbnail (no cost per frame
    in offhand) and as painted captures (21.5 ms a capture and 0.4 ms to
    paint), with the front window unchanged.
  - Not run: WPF, Windows Forms, WinUI 3, Chromium, Electron, a browser,
    File Explorer and file dialogs there, menus and tooltips, a real
    single-instance app, elevated apps, a second display, a scaled
    display, a clipboard write. These decide whether the Remote Desktop
    child session is needed as a second route (see Decisions). The shared
    clipboard and apps that allow one instance are known limits of the
    second desktop, not open.
  - Known limits of the part that is built. Nothing works around them:
    - `open` there refuses a Store app and a program that already runs
      on the person's desktop by looking at the Start menu entry's own
      program. An entry whose program is a host or a launcher is not caught:
      a program that asks the shell, COM or package activation to show
      something (Control Panel's `control.exe`, an installer through
      `msiexec.exe`, a launcher that hands off to an instance already
      running) can put a window on the person's desktop, outside the job.
      A review counted 31 of 103 classic entries on this machine that start
      a host or a launcher. None was started, so nobody has seen it happen;
      the owner may try one.
    - A program that starts between the look at the running processes and
      the start is not caught.
    - Another agent's copy of a program is known by the name of the job it
      runs in and by having no window, shown or hidden, on the person's
      desktop. A program of the person's that made a job of such a name
      and put a copy without a window in it would pass for one. An agent on
      an offhand that names no such job is not known, so its copy refuses
      the start.
    - An app that allows one instance may hand a second start over to the
      copy on another agent's desktop. The line fails and says so when the
      app has ended with no window here; it may have opened something
      there. One that still runs here with no window counts as opened.
    - Two agents that start such an app at the same moment both see no copy
      of it. One of the two may then hand over to the other, and its line
      does not say so: no window of the app comes.
    - Which packaged apps are desktop programs is read from their packages:
      only the entry point `Windows.FullTrustApplication` counts (21 of 38
      packaged entries on one Windows 11 machine). The trust level alone is
      not enough: Windows Back up has that of a desktop program and is a
      Store app. Of the 21 only Paint was run there, so the setting
      `own_desktop.packaged_apps` lets no other start unless a file names
      its package. Notepad is one of them, and it opens again what the
      person left unsaved in it. The agent can write the config file, so
      the setting does not stop an agent that adds a package.
    - One session at a time has the profile folder that is kept; any other
      gets an empty one, signed in nowhere, and is not told so. That is
      also so for a session that starts its browser before the one it
      follows has let go of the folder: it waits 10 s for a browser that is
      still ending, and then takes a spare. What an agent stored in a spare
      is gone with its session. With no folder free, `open` is `refused`
      and names `browser.max_profiles`.
    - A session that is killed leaves its spare full until the next session
      starts a browser. A spare beside a folder that `browser.profile` no
      longer names stays as it is.
    - An app's name opens with no question, as in drive mode, a command
      shell (`cmd.exe`, `powershell.exe`) like any other app. The question
      that stood here was whether `open` there asks first or refuses such
      programs. The owner's decision: neither. A program opened there is
      shown to the person in the watch window, which is on by default.
      With the watch window turned off (`watch.show`, `--no-watch`), or
      when it cannot be made, such a program still starts unseen; `status`
      then says that the person is not shown the desktop, and so does the
      result of `offhand act` when the window could not be made or was
      lost by the end of the run. `type`, `key` and a posted click run
      there only while the person is shown the desktop, so nothing is typed
      into a program that started unseen; whether they reach a command
      shell was not run.
    - `offhand act` makes the desktop for one run, so on it a line names an
      element of a snapshot the caller was never shown. Each element is read
      again when its line runs and judged by the role and name it has then,
      so a risky name still asks; a caller can still press a control it did
      not mean. `offhand mcp` is the route that shows the snapshot first.
    - The source test that forbids `SwitchDesktop` searches the code for
      that name. A link name written with an escape would pass it.
    - No test holds that an app is started suspended, so that it runs
      nothing before it is in the job.
    - Posted input ran on Character Map only, whose controls are windows
      themselves. Still open:
      - It runs only while the person is shown the desktop, and "shown" is
        what the watch window's own list below says: the window is there,
        not that the person looks at it or that nothing covers it. Posted
        input runs behind a window that covers the watch window, and for
        somebody who sees the screen through a capture, which leaves the
        watch window out.
      - The platform is asked before each post, not during one: a part of
        a text (100 characters) or one key that is being posted when the
        watch window goes is posted whole. A window that another program
        hides for a moment stops a long text part way: the error says how
        much was posted, and the caller types the rest.
      - A click by number that an accessibility action performs, `set`,
        `open` and every other accessibility action are not posted input:
        they run with the watch window off, as they did before it.
      - Windows does not keep desktops apart for posted messages. In a
        verifier's test a thread joined to a second desktop posted to
        hidden windows on the desktop it started on, of its own process
        and of another, and the message arrived 4 of 4 times. So the
        checks on the receiving window are the whole protection: it is the
        session's window or inside it, and the agent's own desktop lists
        that window. Tests on handles alone hold it for text and keys; no
        live test does, since every control of Character Map is inside
        its one window. Live, a click for the person's window in front
        was `stale_ref`.
      - A letter for a control that is no text field presses another
        control: its window reads it as an access key. With the Select
        button of Character Map as the target, `type "s"` pressed it 4 of
        4 times. On the agent's own desktop a character now goes only to
        a text field that `set` can write, so a field that offers no
        `set`, and a document or a cell that takes text, are refused too:
        none was run.
      - The same gap is open in drive mode on the person's desktop, which
        this did not change: a typed letter goes to whatever holds the
        keyboard, a button included, and the gate asks about typed text
        only when it holds white space. For the owner to decide.
      - A line break typed into a harmless field can press the default
        button of a dialog, whatever its name: the gate asks about a line
        break only when the target itself is risky. Never run.
      - Text and keys go only to an element that is a window itself. The
        controls of WPF, WinUI and Chromium, and so of a browser and an
        Electron app, are drawn by a parent window and answer
        `unsupported`; no such app was run, so whether its elements say so
        is not known, nor whether a key posted to the parent would arrive.
      - No app acknowledges posted input. An app may ignore a posted
        message, or read the keyboard's state, which a posted key does not
        change. offhand cannot tell: the line is done when Windows has
        queued it. A caller reads the text back.
      - A posted key holds no modifier, so no shortcut. Nor does a posted
        click: with the flag of the message set, a classic list view chose
        a range and Edge told its page, but a classic list box and Windows
        Forms read the keyboard's state and saw no modifier, so it stays
        refused. Nor is a click on a window's frame posted.
      - A posted click and the wheel reach a WPF window only while it covers
        the top left corner of the screen, which is where WPF takes the
        pointer to be: elsewhere they are `unsupported` and the answer names
        `window maximize`. No drag reaches WPF.
      - A posted drag moved a classic slider and a column, selected text in
        a classic field, and moved a slider and a list of a page in Edge. It
        did nothing on a classic scroll bar, in a rich edit field and with
        the browser's own drag and drop, and a Windows Forms control that
        asks whether the button is down reads that it is not. offhand cannot
        tell: only the next look shows it.
      - An app hears every move of a drag and can act on one with the button
        still down. What lies on the way is judged by nobody, and neither is
        what comes over the end after the press until the moves have reached
        it. A drag that is cut short takes the pointer back to its start and
        lets the button go off the screen 500 ms later, since an app can drop
        on what the last move was over: one that sees the way back later than
        that still drops where the drag had got to.
      - A right click on a Windows Forms tree view opened no menu: the
        control asks where the real pointer is.
      - What a posted click lands on is judged by one element's name, the
        innermost there. A harmless one that is not part of what the line
        names passes, and so does what an app puts there after the last
        look: a page that covers its button more than 100 ms after the first
        click of a double click, or a button that slides under the point in
        the moment between the look and the post. That cannot be ruled out
        for a message that is only queued.
      - A page whose script holds Chromium for more than about 200 ms at a
        time can still give an old answer that looks settled.
      - A double click takes Chromium about 400 ms between its two clicks,
        and Windows counts two clicks as one within 500 ms unless the person
        set less. A slower app sees two single clicks.
      - After `key escape` has closed the menu of a Windows Forms menu bar,
        the bar still waits for a key and the next arrow opens its menu. The
        key after that is refused only once that menu shows.
      - The text in a closed Windows Forms list reads with no value in a
        snapshot and with one when read again, so a batch on such a window
        says it changed when it did not.
      - The typing target lasts until the next `observe`, or until `act`
        answers with a window that changed.
      - An accessibility action after a `type` line in one batch could run
        before the app has taken in the text. In one run of 500 characters
        and then a press, the text was whole first; no test holds it.
      - How many characters go in one post (100) and how long a full queue
        is waited for (2 s) are constants, not settings: no run needed
        another value. No pause between characters was needed either.
  - The watch window, what stays open:
    - "Shown" means that the watch window is there to be seen: it exists,
      is not hidden or minimised, lies on a display and is served. It does
      not mean that the person can see it. With `watch.on_top = false` any
      window the person brings over that corner covers it, and with it on,
      another window that stays on top can; nothing looks for either and
      nothing reports it. Posted input goes by this answer, so it runs
      while the watch window is covered.
    - A watch window that another program hides, minimises or destroys is
      gone until the next look, at most `watch.refresh_millis` later, and
      a program that does so at every look keeps it gone. `status` then
      says that it is lost, and `type`, `key` and a posted click are
      `refused` until it is back; nothing else is done about it.
    - It shows over a full-screen app or game. It did, over the owner's
      game, in about 25 runs of the desktop tests (seen by the review of
      this change, not measured here). Nothing checks for a full-screen
      window, and nothing hides the watch window while one is there.
    - It is kept out of every capture of the display, so the person's own
      screenshots and screen shares do not show it either, and somebody
      who works on the machine through a tool that captures the screen
      does not see it at all: for them `status` says "shown" of a window
      they cannot see. Before Windows 10 version 2004 a capture holds a
      blank rectangle in its place (from the documentation of
      `SetWindowDisplayAffinity`; not run).
    - A maximised app is drawn at 0.14 to 0.45 of its size (the review's
      figures, for the sizes `watch.side_pixels` allows), too small to
      read its text. The watch window shows that something happens and
      where, not what a line of text says.
    - The result of `offhand act` does not tell a run that was shown from
      one whose watch window was turned off: it says something only when
      the person was to be shown the desktop and was not. `status` of
      `offhand mcp` tells all five apart.
    - Each server's watch window has a place of its own, counted from
      `watch.corner` along the side of the display and then in the next
      column: 10 at the default size on 1920x1080, 3 on 1280x720. A server
      holds its place by named kernel objects, which Windows removes when
      it ends, so no window that has a place moves when another ends, and
      the next one to look takes the free place. With no place free, a
      window lies over the first place until one is free. A display that
      becomes too small for all of them can change which is where. From the
      second place on, the top line says "agent 2's desktop". That is the
      number of the place, not of the agent, and servers with different
      corners can show the same number. A server older than this change
      holds no place, so a new one can lie over it.
    - It lets every click through, so the person cannot move, hide or
      close it by hand: `watch.corner` and `watch.show` are read when a run
      starts, and nothing changes it while a run lasts.
    - A window that can never be the active one is shown only where it
      touches a window of that desktop that can. That leaves out the input
      indicator Windows draws in a corner of such a desktop, inside the
      program's own process; it would also leave out a tip or a menu of
      that kind that opens apart from its window.
    - The top line is one line: one longer than the watch window is wide
      ends in an ellipsis, and the program's name is its last part, so
      the name is what is cut. At the default width (360, of which 346 are
      for text) and a display at 100 %, the wordings with no name are 240
      to 346 pixels wide with counts up to 99, so they fit and the widest
      has no pixel to spare; behind "9 windows off screen" a name has room
      for about nine characters. Measured by hand with the text measure of
      Windows, not in the window; no test holds it, and a narrower
      `watch.side_pixels` cuts them.
    - A window that reaches over the edge of the screen is drawn in part.
      Measured here: Windows counts the part of a thumbnail to draw from
      the corner of the window's own rectangle, its unseen border
      included, not from the frame it draws. The desktop test saw that
      with a border of 2 pixels (a window another process had moved), not
      with the 7 of a window nobody moved.
    - It sits on the main display, and its margin and the height of its
      top line are not settings.
    - Not run: any app but Character Map, a menu, a tooltip, two programs
      with windows at once, a full-screen window on that desktop, a second
      display, a display at another scale (its arithmetic is unit-tested),
      a change of the display while a run lasts, a session with no
      compositor, a watch window that could not be made, and one that
      could not be put back (what is then said is unit-tested).
  - Linux and macOS: nothing was run. What the rows and the Decisions
    table say of them is from documentation.
- Windows: the desktop tests are run by hand; CI does not run them, so CI
  cannot tell if the `AutoSetFocus` setting stayed on. With nobody at the
  desk Windows sometimes will not bring a new window to the front, and the
  halves that need that are skipped: one (setting a value in front) has not
  run on current code. Run
  `cargo test -p offhand-windows --test read --test act -- --ignored --nocapture`
  with a person at the desk and expect every line to say `RAN`.
- Web pages, on Windows: a browser builds a page's elements only once
  something asks, so the first read of its window held the browser's frame
  and no page. A snapshot now reads a browser-engine window again until a
  page is in the tree, within `web.page_reads` (at most 20) and
  `web.page_pause_millis`. The pauses of one snapshot must fit in
  `limits.request_millis`, so a config with `request_millis` under 250 and
  the default `[web]` is refused. Measured on Edge 159: a page of about
  3,000 elements appeared 120 ms after the first read; 10,000 took about
  1.1 s to appear and 1 s to read; 20,000 took 3 s to read, which is the
  default request limit. Character Map's snapshot time was unchanged. Still
  open:
  - A page of more than about 3,000 to 4,000 elements arrives after the
    reads are used up, so its first `observe` shows the frame only and
    says nothing about it.
  - The snapshot cap of 500 elements cuts a page of more than about 470:
    the browser's frame takes 48.
  - A very large page may fail with `io` at the request limit.
  - Headings arrive with role `text`: core has no heading role.
  - A browser-engine window that has no page pays the extra reads and
    pauses on every snapshot: computed at about 0.4 s, not measured.
  - A browser-engine window is told by two framework names, a constant and
    not a setting. Firefox's is read from its source, not from a run.
  - Not run: Chrome, Firefox, the user's own profile, a real or loading
    page, `offhand observe` or `offhand mcp` against a browser, Electron
    and WebView2 apps.
  - In one of two runs of the page test, the window in front changed while
    the test acted on the page behind it. The cause was not found; a
    person was using the machine.
- What `set` does in a browser on Windows was read from every kind of
  control in Edge 159, which says of nearly all of them that they can be
  set (`mapping::setting`). It is offered where it does something, and on a
  `select` it chooses the option of that name (`platform/choose.rs`). Open:
  - A date, a time and their parts take no value, and `type` on the
    agent's own desktop refuses their parts, which are no text fields. The
    picker their button opens is the way left.
  - A slider a page made of other elements is offered `set`, since nothing
    tells it from one of the browser's. Its value is read afterwards, and
    the line fails when it is not the one asked for, also when the slider
    rounded it.
  - A combo box whose options are elsewhere in the page is offered it too,
    and the line fails and says where to look.
  - An option the page adds after the list first showed some is not waited
    for.
  - Firefox was not read, and its controls are taken at their word.
- The web tests start Edge on a new profile in a temporary folder. Without
  three extra flags Edge signs that profile in to the Windows user's
  Microsoft account and syncs their extensions into it. A canary test
  checks that such a profile holds no account (Edge 159). Run it before
  the web tests on a newer Edge:
  `cargo test -p offhand-windows --test foreground canary:: -- --ignored --nocapture`.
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
    through Windows, 300 ms apart, and through `offhand mcp` two such
    presses stopped a drive batch; no key on a keyboard yet. With a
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
  - The stop key's watch asks for the key's state, so it cannot tell a key
    offhand posts from one the person presses. Core leaves out one reported press for each press of the stop key it
    posted itself, inside the moments it was posting (to
    `safety.stop_settle_millis` after the last), and waits
    `safety.stop_pace_millis` after each such event so the watch counts
    every one. Still open: both defaults (100 and 30) are guesses from the
    10 ms watch and have not been measured on a desktop; `key esc*50` has
    not been run there; a person's press goes unseen in place of an own
    press the watch missed; a `type` whose line break is the stop key
    (`stop_key = "enter"`) is not covered, and with `stop_presses = 1`
    one such line break, a real Enter stroke that core does not mark as
    its own, would stop the session (by reading, not run); the pace,
    which a config may set from 20 to 1,000 ms, is outside
    `limits.wait_millis`. The mark that offhand's events now carry could
    take the place of this counting: not built.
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
  on Windows, with the window not in front, every line was refused; with
  it in front, clicks, typing, keys, `focus`, `set`, `scroll` and moves
  ran to their end, and through `offhand act` a move and a click. Still
  open:
  - Not run through a drive line: a drag, a double click, `open`, another
    keyboard layout, a scroll that moved something.
  - In one stretch of a later run, Windows left a freshly started
    Character Map behind another window on 12 of 15 launches, and in
    front on later ones; drive lines sent to it while it was behind were
    refused as not in front, and nothing was posted. A test form came to
    the front on 4 of 4 launches.
  - One listing of the windows per event, two for a line that names a
    point: its cost on a long `type` is not measured.
  - `scroll` with neither an element nor a point is refused in drive mode.
    Background mode answers `needs_drive` for it, so the advice leads to a
    refusal. The refusal offers a point, which `offhand act` cannot take.
  - The middle of an element can be covered by another window that stays
    on top: only a point is checked against the window that shows there.
  - The window can leave the front between the read and the event. The
    releases a cut line owes go to whichever window is in front by then.
  - Windows, one display at 100%: 24 of 27 elements of a Character Map had
    their middle inside the window's rectangle, and a click posted there
    landed on the element. Two hidden elements and a combo box's inner text
    report bounds that are not screen points; the last falls inside the
    rectangle only by where the window sits. Scaled displays and more than
    one display are not checked.
- `window` lines (the v2 row "Window control"):
  - `window front` has run on no real desktop: only on the scripted one.
    Not known: how often Windows gives the front at the first request,
    whether the key press after a refusal changes its answer, and what a
    lone Ctrl does in the app that is in front then, which is where it
    goes. `cargo test -p offhand-windows --test window_front -- --ignored
    --nocapture` is written for a person to run at their own desk, hands
    off for a few seconds. It measures both ways in one sitting: the
    request alone, with `drive.front_tap` off, then, with it on, the key
    and the request after it, with the session's first request held back
    so that the key is always reached. It prints `PLAIN`, `TAP` and the
    app that took the key. It was written on a machine with no Windows
    and has never been compiled or run.
  - The key is pressed only with `drive.front_tap` on, which is off by
    default: the orchestrator's call, open to the owner, to be turned on
    by default if a desk run shows that the request alone fails and the
    key brings the window forward without harm. The key is Ctrl, a
    constant in core. A lone Ctrl is not nothing everywhere: where the
    mouse setting that shows the pointer on Ctrl is on it draws rings
    around the pointer, Office shows its paste options, a screen reader
    stops speaking, a game may act on it. Alt alone opens the menu of the
    app in front and a function key prints in a terminal, which is why
    neither was taken.
  - On the person's desktop none of the other five lines ran either: a
    minimize of the window in front, which hands the front to the next
    window, whether a restore brings a window forward, a maximize of the
    window in front (asked only in front, since Windows has no request
    that maximizes without activating), and a move or a resize of a
    window behind another.
  - A window on another virtual desktop of the person's (Task View): a
    `window front` that Windows takes would switch the person to that
    virtual desktop. Core does not look which virtual desktop a window is
    on, and this is not checked.
  - A window larger than all the displays together cannot be moved: a
    move is judged with the size the window has, and that rectangle is
    refused. `window resize` first.
  - The session's window is checked by its handle in the list of windows
    before every Win32 call. A handle that Windows hands again to another
    window of the same process passes that check, and the lines then act
    on that window.
  - Four of the verifier's mutations of the Windows code are caught only
    by the ignored desk tests (`own_window`, `window_front`), which CI
    does not run: the gate alone lets them pass.
  - Background mode answers `needs_drive` for all six on the person's
    desktop, the safe reading. A move or a resize of a window that is not
    in front takes no focus, and could be let through there once it is
    measured.
  - A rectangle is refused, never cut to fit, when less than 64 by 64
    screen points of it would show on every display or when it is larger
    than the displays together: both constants in core, not settings. A
    resize under 64 by 64 is a grammar error. One wider than each display
    and narrower than all of them together is taken.
  - A window whose app takes none of a change, or a part of it, is read
    for the whole request time (`request_millis`, 5 seconds by default)
    before the answer says so. Character Map took every size it was
    asked, 90 by 70 too, so no window of an app that holds its size has
    been read back: that answer ran on the scripted desktop only. On Linux
    a window of the test's own that takes one size was asked for another
    under openbox, through the platform, and was answered as it is once
    the request time, 500 ms there, was over.
  - What a window's frame offers the person is not looked at: Character
    Map has no maximize button and no sizing border, and was maximized
    and resized.
  - The picture is forgotten when a line that moves, resizes, minimizes,
    maximizes or restores starts to act, also when the line is then
    refused and changed nothing; the `stale_ref` a point then gets says
    that a `window` line came, whether it ran or was refused. Element
    numbers stay good: an element is read again before each line.
  - On the agent's own desktop no line raises a window above another one
    of that desktop, and a minimized window lies at the bottom left of
    its screen, 160 by 28 screen points, since no taskbar runs there. How
    the watch window shows a minimized or a maximized window is not
    checked.
  - Not run: more than one display, a scaled display, `offhand mcp` on a
    desktop, a window of another process integrity level.
- `window` lines on Linux X11:
  - What ran is on a virtual X server only (Xvfb), with openbox 3.6.1 and
    with no window manager, in WSL; the display step of the Linux CI job
    runs the same tests. No other window manager, no compositing one and
    no real desktop has run. XWayland has not run either: by reading, a
    drive line is `refused` there through the stop-key watch, before the
    platform is asked.
  - Openbox keeps the place a `_NET_MOVERESIZE_WINDOW` asked for as one in
    the window's own gravity, whatever gravity the message named. Asked in
    static gravity, a framed window of north-west gravity that was moved
    to 150,120 came back from a maximize and a restore at 151,140, the
    frame's 1 and 20 further (3 of 3), and a move to 150,120 was then
    taken for the place it had and ignored for the whole request time (2
    of 2). So a place is asked in the window's own gravity where that is
    static, and otherwise as the place of the frame's corner in north-west
    gravity; both then came back at 150,120 and took the move again. A
    window of another gravity is asked in north-west gravity too, and that
    is not right for each. In the review of this work, each moved to
    150,120, maximized and restored: a window of north gravity and one in
    no frame came back there, as north-west and static did; one of
    north-east gravity came back at 148,120, of west and of centre gravity
    at 150,127, and of south-east gravity at 148,95, and the same move was
    then ignored for the whole request time. Nothing is done for those
    yet, and no test holds them. A window manager that frames a window and
    gives no `_NET_FRAME_EXTENTS` puts it elsewhere than asked, and the
    line is then `refused` with the place it has.
  - A window manager moves a window it brings back in steps: openbox moved
    one every 16 ms for 160 ms, so two reads 5 ms apart agreed in the
    middle of the way, and the restore of a window minimized while
    maximized was answered with a place on that way. A line is now
    answered once twenty reads in a row, 5 ms apart, have given the window
    the same, state, rectangle and front: about 100 ms after it stopped. A
    window manager whose steps are further apart than that would still be
    answered on its way. The count and the gap between two reads (5 ms)
    are constants of the platform, not settings; the code holds the two
    together to at least 100 ms.
  - ICCCM's request for the restore of a minimized window is to map it,
    and openbox gives a window that is mapped the front and the keyboard:
    while the platform still mapped one, the window took the front before
    it began to move. The Linux platform therefore says of every X11
    desktop that a restore may take the front, and drive mode refuses
    `window restore` of a minimized window and names `window front`, also
    under a window manager that would have left the front alone: which
    ones do is not known. `window front` (`_NET_ACTIVE_WINDOW`) brought a
    minimized window back under openbox, still maximized if it was
    minimized so; a window manager that does not is answered `refused` by
    the read-back, and the window then comes back by the person's hand
    only. A platform that has not said is taken for one whose restore may
    take the front (the trait's own body); Windows says that its own does
    not. The Linux platform maps no window any
    more: a restore of a window that its own read finds minimized, as one
    the person minimized after core looked, asks nothing and is `refused`,
    and names `window front`. What is left is a window minimized after
    that read, during a restore that undoes a maximize: nothing maps it,
    and the line is `refused` by the read-back. A line that posts input to
    a minimized window is refused there and names `window front` alone.
    The picture a session holds is not forgotten for `window front`, also
    where it brings a minimized window back.
  - `window front` and `window restore` of a window on another workspace
    are refused, not asked: the person can bring the window to their
    workspace. The workspace is checked first, since openbox marks a window
    on another workspace Iconic and it reads as minimized (seen in CI). A
    window on every workspace, or a desktop that names no workspaces, is
    asked. Because it reads as minimized, `window minimize` of a window on
    another workspace is answered as run with nothing asked, and `window
    move`, `resize` and `maximize` are refused as for a minimized window
    and name `window front`, which is refused in turn.
  - Openbox marks a shaded window, one rolled up into its title bar,
    Iconic as well, so it reads as minimized too: `window restore` of it
    is refused and names `window front`, `window minimize` is answered as
    run with nothing asked, and `window front` unshades it (10 of 10 in
    the review of this work; no test holds it).
  - A request stays with the X server while the window manager is stopped
    and not ended: lines that were answered `refused` after the request
    time, since nothing had changed, took effect once the window manager
    ran on. Seen under openbox in the review of this work; no test holds
    it, and nothing takes a request back.
  - With no window manager nothing keeps a window folded or full or says
    which window is in front, so those lines are `unsupported` there. Such
    a display has no list of windows either, which the test stands in for:
    offhand lists no window there by itself.
  - A window manager that does not list a request in `_NET_SUPPORTED` is
    answered `unsupported`, also where it might take the request all the
    same; minimize is asked of every one, and one that ignores it (a tiling
    window manager may) is read for the whole request time.
  - Whether a window manager brings a window it maximizes forward is its
    own; core asks for `window maximize` on the person's desktop only of a
    window in front, as on Windows. Under openbox a window that was
    maximized, and one that was restored from maximized, behind another
    window stayed behind, through the platform.
- Windows, posted input:
  - `SendInput` does not say when Windows blocks input bound for a window
    of a program run as administrator. In a drive batch the watch for the
    person's input now fails such a line with `io`: its hooks do not see
    the event go by. That was seen in the desktop test of the watch, not
    in a batch.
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
  - On Windows a notch of the wheel is not sent where it would choose from a
    closed list, which each notch asks UI Automation first. No real wheel was
    turned over one. On Linux nothing asks.
  - A wheel line can succeed with no effect: Character Map's grid ignored
    the wheel while its font list took it. Through `offhand mcp` in drive
    mode, `scroll #2 down 3` over the grid ran, and no change was seen in
    3 looks.
  - `cargo test -p offhand-windows -- --ignored` now also runs tests that
    post real input. They post only while the Character Map they start is
    in front, and Windows often does not bring it there. The test of the
    input watch (`--test person`) is one exception: it starts nothing and
    posts four events that do nothing, whatever window is in front. The
    test of `window front` (`--test window_front`) is the other: with
    `drive.front_tap` on it presses Ctrl once while its Character Map is
    behind, in the app that is in front.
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
  - The picture for MCP is built: it is of the session's window only, and
    it is fitted into what the reply leaves of the 1 MiB message cap, as
    base64 (see the next question).
- The picture in the MCP `observe`:
  - Automatic by default, or only on request? Every small dialog under
    `screenshot.few_elements` costs a picture. The project's owner
    decides.
  - Whether 10 is the right default, and whether the frame's own elements
    should be left out of the count. Leaving them out needs the platform
    to mark them. On a test form with two fields, 6 of the 8 usable
    elements were its frame's.
  - `screenshot.few_elements` has no upper bound. A larger number only
    means a picture more often.
  - A reply can still pass the message size: when a capture fails with a
    long error close to the limit, or through its text or the caller's id
    alone. Replies are not capped.
  - Windows can give a closed window's handle to another window of the
    same app (see the question on window handles). The session would
    follow it, and so would the picture.
  - The MCP tests written before the picture run with
    `screenshot.few_elements` at 0, so they do not cover the automatic
    picture.
  - How often and by how much a picture is made smaller are constants,
    not settings.
  - With `json: true` the line about the picture is still text.
  - Nothing limits how many pictures a caller asks for.
  - The line about the picture gives the screen rectangle, in screen
    coordinates. A caller could take those for what `act` takes, which is
    a pixel of the picture.
  - Not run: a picture made smaller from real pixels, a scaled display, a
    harness that shows the picture.
- The person's own input pauses a drive session, on Windows:
  - The first drive batch of a session keeps the grace, so one shorter
    than `drive.pause_grace_millis` (300, at most 1,000) is not paused by
    input inside it. `offhand act` starts a session with each run, so
    every run of the command has the grace, and a caller that runs it
    again and again with short batches is not paused by input in the
    first 300 ms of each. Closing that needs memory between two runs, as
    the pause that does not carry does (see `offhand act`).
  - A batch after the first has no grace, whoever started it, and neither
    has the first one after `unpause`. A person who approves each call in
    their harness with a click, and whose hand still moves when the batch
    begins, pauses it; `drive.pause_on_move = false` lets the move pass.
    Core cannot tell that batch from the next one a caller cut. Not run
    with a harness.
  - When every line of a batch ran and the last look pauses the session,
    the batch's result has no field that says so. The caller learns it
    from `status`, or from the next `act`, which is refused.
  - With a window of a program run as administrator in front the watch is
    blind. Posting stops, because the line fails, but the session is not
    marked paused.
  - When Windows removes the hooks without a word, the first event after
    that is posted before the check fails.
  - The check waits 250 ms, a constant, for the hooks to see an event
    offhand posted. A slow machine can fail it.
  - Input between two batches is not watched, by the privacy rule: the
    hooks are set only while a batch acts or `unpause` listens.
  - Another program that posts input with offhand's mark passes for
    offhand. Input that another program posts without it pauses the
    session as the person's does.
  - Raw input in place of the hooks is not measured.
  - How much the hooks slow the person's own input while they are set is
    not measured.
  - Whether an accessibility action in drive mode (`set`, `focus`) makes
    input without the mark, and so pauses its own session, is not checked.
  - A batch the pause ends answers about 1 s after the input that paused
    it (1.0 s in the run on a Character Map). Nothing is posted
    meanwhile: it watches the stop key for `safety.stop_millis` (600) and
    50 ms more, so that presses that add up to a stop are reported as the
    stop, and then looks for a change of the window as after any batch
    that acted. Whether the caller should hear sooner is not decided.
  - The stop key's message, `status` after a stop, and the description of
    the tool `unpause` speak of the person, where another program may have
    posted the input: in the run, a script's pointer move paused a batch
    and a script's two presses of Esc stopped one. The description is a
    golden contract, so rewording it is a breaking change; the project's
    owner decides.
  - Not run: a batch paused by a real person's mouse or keyboard; a
    pointer move another program posted paused one (see the row).
- A point in `act`:
  - Another window can cover the point between the last check and the
    event.
  - The element at a point may be an inner part of a risky control, with
    no name of its own, and only that part is judged. A numbered inner
    element has the same weakness.
  - A window whose title holds a risk word makes a click on its empty
    area ask the person.
  - `move` and `scroll` over a disabled element at a point are not
    refused. By number they are.
  - Background mode asks the person about a press on a point, and then
    answers `needs_drive`.
  - A window that moves while the question is open makes the line stale.
  - Not run on a real desktop: a drag on a point, a press on a point over
    a risky element or over no element, a covered, moved or resized
    window. A picture made smaller and a display scaled above 100% ran on
    the fake platform only.
- `offhand doctor`: with `--json`, a run that finds a problem prints
  `"ok": true` and ends with 1; the verdict is in `data.problems`. Decide
  whether `ok` should follow the exit code. Not run as administrator; the
  home folder in a path is shortened to `~` only when spelled as the
  environment spells it.
- Windows: a snapshot costs three requests, one of them only so that a
  password field's value is never asked for; it roughly doubles the time
  (Character Map: 27 elements in 84 to 148 ms). One later run of
  `offhand bench` on a Character Map of 27 elements gave a median of 37 ms
  for the snapshot. Measure on a large window before deciding whether to
  keep it.
- Windows, a dialog that opens while a line types: not run with real keys,
  which only the person's desktop takes. What ran, on a desktop of offhand's
  own: Windows named a modal dialog, a dialog of that dialog and a tool
  window as the active window of their app, and the app's own window while a
  list or a menu was open. A person holding Ctrl, Shift, Alt or the Windows
  key while a line types was not run either. Two gaps stay. A key waits in
  its app's queue, so an app slower than `drive.type_pause_millis` may give
  the dialog a key that was posted before it opened. And a dialog drawn
  inside the window, as a web page's is, takes no keyboard from it.
- Windows: display scaling above 100% and owned dialogs (Save As, message
  boxes) are untested. The process now makes itself per-monitor DPI aware; no
  run on a scaled display has checked the bounds.
- MCP 2026-07-28 describes servers as stateless. `offhand mcp` keeps the
  protocol context per request, and keeps the bound window, the snapshot,
  what its last picture showed, the stop and the pause for the life of the
  process. Decide whether each call should carry
  a session handle instead, which changes the tool schemas.
- Element numbers hold for one snapshot only. Between two snapshots of
  the same Character Map the count went from 27 to 28 and back, so the
  numbers after the extra element shifted, and a caller that kept a
  number from an earlier snapshot named another element: the session
  refused it as disabled, by luck and not by a rule. The snapshot number
  in `act` protects only a caller that sends the number of the snapshot
  its element numbers came from. Which element came and went is not
  known.
- `offhand mcp`: a message may hold 1 MiB, a constant and not a setting, and
  a message of exactly that size that ends in CRLF is refused. Nothing limits
  how many `observe` calls a caller makes, with or without a picture. An error for a message whose id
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
  The element at a point has no handle either, so its place on screen
  stands in for it too, and the yes to a drag covers the element at each
  end.
- The question hides text bound for a password field, or for one that takes
  card details, for `type` and `set`. A `key` line that makes a character
  into such a field shows only how many characters it types, as `type` does.
  For `set` on a password field the reason reads `types into a password
  field`, though `set` types nothing. `safety.confirm_chars` has no upper
  bound: 4,000,000,000 loads, and what a question of that many characters
  does to the dialog has not been run.
- A web page names its own buttons, so a hostile page can call a "Pay" button
  "Next". The risk-word rules cannot catch that; decide what else guards a
  click inside a browser (the page's address, the element's role, a
  screenshot shown in the confirmation).
- `offhand act` in background and drive mode: two runs of the command
  share no memory, so the mark `offhand observe` prints stands in for the
  snapshot, and `act --snapshot` runs nothing when the window no longer
  reads as the mark says. Still open:
  - An OS can give a closed window's handle to a later window. The mark
    holds the handle and cannot see that.
  - With `--json`, a batch that a line stopped prints `"ok": true` and
    ends with 1, as `offhand doctor` does for a problem and
    `offhand observe --screenshot` for a picture it did not write.
    Decide the three together.
  - In text form a command that fails prints its message and no error
    code. A line that stopped a batch does print its code.
  - The command can never take a point in a real mode: it sends no
    picture. Its refusal tells the caller to observe with
    `screenshot: true`, which only the MCP tool has.
  - A pause does not carry from one run of the command to the next: one
    batch per process, and no state is kept. Keeping it would mean writing
    a file, which the project's owner decides.
- `offhand act --help`, `offhand observe --help` and `offhand mcp --help`
  print the whole help text, which holds the options of every command; no
  command has help of its own.
- After a batch that acted, core looks whether the window changed:
  `limits.change_looks` looks (at most 20; 0 turns it off) with
  `limits.change_pause_millis` between two. The pauses of one batch must
  fit in `limits.wait_millis`, so a config with `wait_millis` under 300 and
  the default looks is refused, with a message that names the keys.
  Measured on a Character Map of 28 elements, medians of 10: a click whose
  change shows at once was seen at the first look in 10 to 15 ms (1 to 2 ms
  with looks off); a batch that changes nothing took about 350 ms, 300 of
  it the pauses. The MCP tool `act` and the loop of `offhand run` then read
  the window until two reads `limits.settle_quiet_millis` (150) apart are the
  same, for `limits.settle_most_millis` (1500) at the most. A window that
  reads as before keeps its snapshot number. Of a window with more elements
  than are printed only what is on screen is waited for
  (`Platform::moved`, which Windows alone answers): what changes off screen
  after the first read is in the next one that reads the window whole. A window an `open` line brought
  on the agent's own desktop is the session's for good only once a line other
  than `wait` and `open` ran on it. Still open:
  - A page that takes longer than the looks to begin to change is taken as
    settled while it still shows the old one; a `wait` line answers with the
    new one.
  - A look at what is on screen leaves out password fields, so that none is
    asked what it holds. One that newly appears in a long window, with
    nothing else changed, is seen by the next whole read only.
  - What is printed is what overlaps the window, and what is looked at is
    what the app says is on screen. Where the two differ, a change can be
    seen one read late.
  - The parts inside a password field are not marked as one by the OS, so
    a whole read asks them for a value too. It is dropped and never
    shown; not asking would take a request for each element.
  - `offhand act` on the command line does not print the window.
  - A look reads again the elements the snapshot listed, one by one, up to
    `limits.snapshot_elements` of them, and not the whole window. An
    element that newly appeared is seen only when a listed one changed
    with it. A platform read of the whole window that keeps the element
    handles it gave out would see new elements and cost one request.
  - Not measured on a large window. Extrapolated: about 1 to 1.4 s for a
    batch that changes nothing at 500 elements.
  - Changed is judged against the snapshot the batch started from. Decide
    whether to judge it against a reading taken right before the batch.
- `offhand bench`: the default of 5 runs is a constant behind `--runs`.
  Decide whether it should be a setting. It times no action, which its row
  asks for.
- `offhand apps` and `offhand displays`, on Windows: a display's number is
  its place in the list, so it changes when a display is added or removed.
  `scale_percent` is unproven on a scaled display, and more than one
  display has not been listed.
- `open`, on Windows:
  - An `open` that timed out can still launch late: nothing cancels the
    shell's call. Each timed-out call leaves a thread behind, and nothing
    caps how many.
  - A panic on the shell's thread is reported as a timeout.
  - An address whose scheme is not in `safety.open_schemes` asks the
    person, and on yes is opened as written, schemes that run a local
    handler included. The project's owner has been asked whether to refuse
    those instead.
  - A bare app name opens with no question, and so does an address whose
    scheme is in `safety.open_schemes` when it names a host, as
    `https://example.com` does, or one mailbox after `mailto:`. Any other
    address in a listed scheme (`ms-settings:display`, `tel:+123`) asks the
    person, as one whose scheme is not listed does, and on yes is opened
    as written.
  - Text that starts with a scheme and a colon and is not in the shape of
    an address (`https:\..\Windows`, `https:C:\Windows`, `ab:/Windows`,
    `https://user@host`) is refused by core with `invalid_command` before
    anyone is asked, and a `file:` or `shell:` address with `unsupported`,
    so none reaches the shell. What the shell does with such text was not
    run, and nothing here depends on it.
  - That reading is strict, and refuses valid addresses that no yes can
    open, which were asked about and then opened before it: a name before
    the host (`ssh://user@host`, `sftp://sam@host/`,
    `git+ssh://git@github.com/x/y`), a `/` with no host before it
    (`msteams:/l/meetup-join/19:meeting_x`, `onenote:///C:/notes/a.one`,
    `ldap:///o=x`), a `|` (`ms-word:ofe|u|https://example.com/a.docx`),
    more than one host (`mongodb://h1,h2/db`), and a `%` in the host
    (`https://%65xample.com`). Nobody has asked for these. The option that
    stays open is to read them as addresses that are always asked about
    and never opened unasked. Not built.
  - An address whose scheme names no host (`mailto:sam@example.com`,
    `ab:thing`) is written as a file's stream on NTFS is, `name:stream`.
    Of these only `mailto:` and one mailbox opens unasked, where a file
    lists `mailto`. What the shell does with one whose scheme has no app
    was not run.
  - A host is judged by how it is written, and not by the URL Standard's
    parser: letters, digits, `-`, `_` and dots, any character outside
    ASCII that shows, or in brackets an IPv6 address by its groups, one
    `::` and an IPv4 tail, whose shortest form is not asked for. A bad
    host of that shape goes to the scheme's app as an address.
  - Not built: a refusal of characters that look like ASCII ones after
    the `//` of an address, such as the fullwidth quote, backslash, at
    sign, colon and full stop. They pass as letters of a host or of a
    path, and change nothing unless the scheme's app turns them into the
    ASCII ones.
  - Not built: a limit on how long an address may be.
  - A scheme of a file's own, in the form `scheme://host`, opens unasked
    once the file lists it. What that scheme's app does with the host and
    what follows is the risk of whoever lists it, and the agent offhand
    serves can edit the file.
  - In one run of three the opened window was not seen to take the
    keyboard.
  - Not run on a real desktop: a folder, an address, a packaged (Store)
    app.
- `set` and focus: `set` writes the value through the element's own
  accessibility action, with no keyboard, but for a field that only the
  keyboard writes, where it checks who has it (see the row "`set` verifies
  focus landed in the field"). Open there: a page that moves the keyboard
  on a moment after it showed a character gets what is typed in between;
  and in a field for a password or a card nothing shows whether the page
  read a key, so each waits for the same 15 looks and the next goes out.
  A page that is busy for longer and then gives the keyboard to another
  field gets the rest of the secret there, where it may stand in plain
  sight. The place of the caret (AT-SPI's `CaretOffset`) might tell
  of each key without the text; no browser was asked for it.
  The risk that row names lives in `focus #N`, or a click, followed by
  `type` or `key`:
  offhand checks that the keyboard is inside the session's window, not
  that it landed on the named element. Reading the focused element back
  after `focus` would close it. In one run on Windows, through `offhand
  mcp --mode drive` on a Character Map, `focus #4` was seen to put
  keyboard focus on the named field: the next snapshot marked the field
  focused, and the text typed next landed there. That is one run on one
  app; whether to build a read-back still waits on the project's owner.
- No telemetry rests on two guards: `deny.toml` for the crates offhand
  depends on, and `crates/core/tests/network_rules.rs` for its own code. A
  later tier that needs the network must add an explicit exception to
  both. The v2 model endpoint did (see Own key under Brain): `deny.toml`
  takes `ureq` under the binary crate alone, `http` under `ureq-proto`,
  `native-tls` under `ureq`, `openssl`, `schannel` and
  `security-framework` under `native-tls`, and `openssl-sys` under
  `native-tls` and `openssl`, and the source test takes the name `ureq` in
  `crates/offhand/src/run/own_key.rs` and nowhere else, and in that file
  no line with `pub` but the model and how it is made. `cargo deny
  check` (0.22.3) passed on them on Windows, where the 37 crates the
  change adds to `Cargo.lock` all carry MIT or Apache-2.0. `x11rb` 0.14.0 and the nine crates it brings were read against the
  ban list and the license list by hand, and none is on the first or off
  the second. `cargo deny check` was not run on them by hand, as it is not
  installed where they were added; the CI job `deny` ran it on them and
  passed, on `6bad577`. `x11rb`
  can reach an X server over TCP, and has no feature that takes that path
  out, so offhand never calls its connect: it opens the Unix socket of a
  display of this computer itself and hands `x11rb` the stream. That one
  file, and two tests that listen for a connection that must not come, are
  the exceptions `network_rules.rs` lists; a test holds the file to Unix
  socket names. `zbus` 6.7.0 is in since, with its default features off
  and the one feature `core`: its messages, the words of its handshake and
  its wire format. Its own connection, runtime and socket code come with
  the features offhand leaves out, so the tree holds no `async-io`, no
  `socket2`, no tokio and no async runtime at all; offhand opens the bus's
  Unix socket itself, as it does the X server's, and waits on it with
  std. The eight crates it brings (`zbus`, `zbus_macros`, `zbus_utils`,
  `zcheapstr`, `endi`, `hex`, `serde_repr`, `uuid`) were read against the
  ban list and the license list by hand, like the thirteen the lock file
  names for other features and targets and that no build takes; none is
  on the first or off the second. `cargo deny check` has not run on them
  either, advisories included. A test holds the workspace to that feature
  line and the lock file to none of the crates that open sockets, and
  `network_rules.rs` forbids the `zbus` names that open a connection and
  lists one more test that listens.
- Linux: research recommended raw `zbus` for AT-SPI and `x11rb` for X11
  (XTEST for input, Composite for capture, a poll of the keymap for the
  stop key), and the project's owner made that pick on 2026-12-18; the
  Decisions table holds it. It is still to be proven in CI under a virtual
  X server, and the owner allowed installing the Linux test packages in
  WSL on the build machine. `x11rb` is in, for listing and for pictures,
  and `zbus`, for reading a window's elements. The pictures' tests have
  run in WSL, as the CI step is written, and passed in CI on `3aaeb72`. The listing's tests on a virtual X server
  passed in CI on `6bad577`; the reading's have run in WSL, as the CI
  step is written, and passed in CI on `3aaeb72`. The biggest risk found was that AT-SPI gives no window id, and GTK4 no
  screen position. Settled for what was tried, GTK 3 under openbox:
  - A window's accessible frame is found without a window id. The apps
    asked are the ones whose bus connection belongs to the process the
    window names in `_NET_WM_PID`, which the bus itself says. Of their
    frames, the one whose name is the whole of the window's title is
    taken where its place is the window's too, the place being what the
    app draws in or that with the window manager's frame around it
    (`_NET_FRAME_EXTENTS`), since GTK 3 gives the second. The title alone
    is enough only where the app gives the frame no place. Where several
    frames have the title or none has, the one at the window's place is
    taken. Anything else is refused with `unsupported` and nothing is
    read: a frame with the title at another place, and one window and one
    frame alone, are not taken for the same thing. Two windows of one
    process with the same title at the same place cannot be told apart
    and are refused.
  - The read is bounded. The answer to each request, or to each hundred
    sent together, arrives within `limits.request_millis` of the send in
    all, whatever else arrives meanwhile, or the read ends with `io`; so
    does a line of the handshake. One message is 16 MiB at most, where
    D-Bus allows 128: a level of 12,036 children is 0.7 MiB, and the most
    elements offhand reads, 50,000, would be 3. An app that hangs ends
    the read of its own windows only, and one connection is opened for
    each snapshot.
  - An answer is what the connection that was called says to that call,
    by the number of the call it answers and the sender the bus stamps on
    it; a refusal may come from the bus itself. Anything else that
    arrives is dropped. A call to a name goes to the connection that
    holds the name, which the bus is asked for first.
  - A part of a window is not printed as the window. An element that
    went away while its app lives is left out; when the bus says that the
    app itself is gone (`ServiceUnknown`, `NameHasNoOwner` or `NoReply`),
    the read ends with `io`.
  - A bus address is taken when it names a Unix socket by its file
    (`unix:path=`), by its abstract name (`unix:abstract=`) or as the
    socket `bus` of the folder `XDG_RUNTIME_DIR` names
    (`unix:runtime=yes`), and refused with `unsupported` otherwise.
  - GTK 3 does not answer AT-SPI's cache interface with at-spi2-core
    2.60 (`GetItems` is an unknown method), so the tree is read by asking
    each level's elements together, in two or three round trips a level:
    35 ms for 188 elements, 1.36 s for 12,036, at best.
  Open from the reading:
  - Toolkits not tried: GTK 4, Qt, Electron, Java. Each may
    name roles, states and frames its own way; the role table was written
    from libatspi's list and checked against GTK 3, LibreOffice and
    Chromium.
  - Chromium 159 gives nothing with the session's switch off, its window
    and no element inside with it on, and all of the page when it is
    started with `--force-renderer-accessibility` as well. No call writes
    into a page's text field (it offers no `EditableText`), so drive mode
    types there, for `set` too. Text with a link in it holds U+FFFC where
    the link is. It keeps a page's field marked as focused while its
    address bar has
    the keyboard, so an element of a page is believed only when none
    outside it says so, and with two pages in one window that both say so
    a `type` or `key` line is refused. In Chrome 158 (Xvfb, 2026-12-23)
    `focus` and `type` with the address bar open put the text in the
    field, where main put it in the bar, and a password was asked about.
    Two pages in one window ran against a stand-in only.
  - GTK 4 gives no screen position. By the rule above its window is
    matched by title alone, which any app can set, so two windows of one
    app with one title, or a window whose frame has another name than
    its title, are refused;
    and its elements would have no bounds. Not run: `gtk-4-examples` was
    not installed.
  - Wayland: offhand needs an X11 display, and an app under XWayland was
    not tried.
  - The session's switch for accessibility (`IsEnabled` of
    `org.a11y.Status`) was off in every run and GTK 3 was read all the
    same. `offhand doctor` calls the switch a problem, since toolkits are
    said to look at it; none that does was tried. Since at-spi2-core 2.62
    the bus launcher no longer reads or follows the GSettings key
    `toolkit-accessibility`: the switch is on while a tool listens for
    events on the bus, or once it is set over D-Bus (read in
    `bus/at-spi-bus-launcher.c` of 2.62.2 against 2.56.0 to 2.60.0). So a
    2.62 desktop with no screen reader running gets this problem, and
    doctor's fix sets the property with `busctl`: on a private bus of
    2.62.2 `gsettings set` left the switch off and the `busctl` line
    switched it on. Open: whether offhand switches it on itself while it
    reads, as a screen reader does, which also writes that key.
  - The process behind a bus connection is what the bus daemon says. An
    app in a sandbox or a container may reach the bus through a proxy,
    under a process id that is not its window's: its windows would be
    refused. Not tried.
  - An element's description, its relations to other elements and the
    text of a document are not read, and nothing is done to an element:
    every action on an element answers `unsupported`, so `set`, `focus` and
    the state lines of `offhand act` do not run.
  - Any X client can make offhand print a tree that is not the window's.
    It can set the root window's property `AT_SPI_BUS` to a socket of its
    own that plays the bus, the registry and the app: a fake of 2
    elements was printed for a real window of 260, with exit 0, and
    `offhand doctor` said that the bus answers. Or it can write its own
    process id into a window's `_NET_WM_PID` and put a frame with that
    window's title on the real bus: done before the frame's place was
    held to the window's, and a client can give its frame that place
    too, which was not tried. X11 gives
    the clients of one display no protection from each other, and the
    bus says who a connection is, not what its windows are. Reading is
    all offhand does on Linux today, so what is at stake is what a
    person or an agent is shown. It must be settled before anything acts
    on a window on Linux: an agent could be shown a harmless button
    where the real window has another.
  - `offhand doctor` changes what it measures. Its question to
    `org.a11y.Bus` makes the session bus start the accessibility bus and
    the registry where they are not running (D-Bus activation), and so
    does a read of a window that has to ask the session bus where the
    accessibility bus is. offhand asks for that start in so many words
    (`StartServiceByName`) when nothing holds the name.
  - What the limit does not bound, after the above: the connecting to a
    bus's socket itself, since std has no limit for a Unix socket; a
    write to a bus that reads a byte at a time, where each write that
    moves anything starts a new wait; and a whole read, which is as many
    waits as the window has levels and chunks of a hundred, each bounded
    alone. The X server's side is as it was (see the listing below).
  - The tests on a display read the widgets of GTK's own demos by role,
    name and state, and have run with the GTK 3 of Ubuntu 26.04 only.
    They were loosened to hold no exact number of widgets, but the
    GitHub runner's GTK may still show the demos another way.
  - The place check is new and was tried with openbox only, where GTK 3
    gives the place of the window manager's frame. A desktop where a
    window draws its own shadow, or a toolkit that gives another place,
    may have every window refused. Not tried.
  - A real desktop was never used: every run was under Xvfb with
    openbox, in WSL, as root.
  - `a_list_is_read_and_the_value_of_a_password_field_is_not` holds the
    place the list box window was read with to the place `xwininfo`
    gives a moment later. Run alone it failed 6 times in 30: the window
    was 402 pixels wide when read and 469 when `xwininfo` was asked. In
    the CI step, with the other tests around it, it failed 3 times in
    32 runs of 9 tests and in none of 14 runs of the 5 tests before the
    pictures; with so few runs that is no difference to speak of. The
    test, and the tests of pictures that wait for a listed window, now
    wait, at most 20 s, until two listings 0.1 s apart agree on the
    window before they read it. Whether that ends the failures is not
    known yet: the 60 runs alone that would say were not taken, on a
    machine with no window manager or GTK demo.

  Settled for the pictures, for what was tried (Xvfb 21.1.22, openbox
  3.6.1, GTK 3, and xcompmgr 1.1.8 by hand):
  - The pixels are read with the core protocol's `GetImage`, and of
    Composite only a question is used: `NameWindowPixmap` answers for a
    window the server keeps a picture of and fails for any other.
    offhand redirects no window itself, which the research would have
    had it do. The pixmap of a window that was just redirected starts as
    a copy of the screen: the first read of a covered window, right
    after another program redirected it, held 12,628 pixels of the
    window in front, and none once the app had drawn again, which a slow
    or hung app does not do.
  - So what a window gives depends on the desktop. With a compositing
    manager, and for a window with a depth of its own (32 bits) without
    one, the picture is the window's own and whole, covered or partly
    off the screen. Otherwise it is read from the screen: a covered
    window is `unsupported`, and one partly off the screen gives the
    part on it. Without the check, `GetImage` on a covered window gave
    black where the other window was, and `BadMatch` for one partly off
    the screen. A window that is not shown (minimised, on another
    workspace, unmapped) is `unsupported` either way; one its app
    unmapped also leaves the window manager's list, so it is `stale_ref`
    once the windows are listed anew.
  - A depth of 24 or 32, in 32 or 24 bits a pixel, either byte order,
    with a byte each of red, green and blue is read, by the server's
    setup (pixmap format, byte order, the visual's masks). Anything else
    is `unsupported` and names the depth. Alpha is never read. A picture
    of more than 64 x 1024 x 1024 pixels is refused before it is asked
    for: twice a display of 7680x4320, a reply of 256 MiB at most.
  - The scale of a picture as captured is 1; `Xft.dpi` does not enter.
  - Fastest of five, release build, the whole command with its PNG: a
    window of 810x656 in 16 to 20 ms, the display of 1280x1024 in 24 to
    27 ms, in two rounds.

  Open from the pictures:
  - xcompmgr was the only compositing manager tried, by hand; the tests
    redirect the windows themselves and own its selection themselves. No
    manager that draws with OpenGL was tried: picom, mutter and kwin, nor
    xfwm4. Not tried either: a manager that draws into the overlay
    window, where the root window, which a display is read from, may not
    hold what the screen shows; a window in 32 bits of a real toolkit
    (GTK 3 made none under xcompmgr); a manager that stops redirecting a
    full-screen window.
  - A capture has no time limit of its own: each request to the server
    waits at most `limits.request_millis`, and a capture sends several
    (the look at the window, the windows in front, the pixmap's name,
    the read), so one can take several times that. For a window the
    server is held all that time, but for the conversion of the pixels.
  - A reply whose header claims 4 GiB makes `x11rb` set aside that much
    before it reads a byte: a server that sent one (a test's own, not a
    real X server) took 18.9 s, then the capture ended with `io`. This
    holds for any reply over the connection, on `main` too, and nothing
    here bounds it.
  - Pixels a window's app has not drawn are read as if it had, and
    nothing waits for a drawing, which the Damage extension would tell.
    The project's owner may decide otherwise; for now it is accepted and
    written down, not built around. Seen on Xvfb with windows of the
    tests' own:
    - A pixmap just made for a window holds what was on the screen there:
      right after another program redirected a covered window, the first
      read held 12,628 pixels of the window in front.
    - Under redirection, a window with no background that drew once and
      stopped (a hung app), covered when redirection started, gave half
      of the cover's pixels in every picture while it did not draw again.
      A live GTK app did not show it in about 850 pictures.
    - With nothing redirected, a window with no background that is
      uncovered keeps on the screen what was in front of it until its app
      draws: one that did not draw again gave the cover's 5,000 pixels of
      its 60,000.
    So the picture of a slow or hung app's window can hold another
    window's pixels.
  - A compositing manager may draw the screen into the Composite overlay
    window, which `QueryTree` does not list: with nothing redirected, a
    window on the overlay over the window gave a picture with the
    overlay's pixels. So while a program owns the selection
    `_NET_WM_CM_Sn`, a window of which the server names no pixmap answers
    `unsupported`, and the screen is not read for it (a live test owns the
    selection itself). The overlay window is not asked for. A program that
    draws on the overlay and owns no such selection is not seen, and what
    it draws over a window can still be in that window's picture.
  - With no compositing manager, any mapped window in front refuses the
    picture: a menu or a tooltip of the window's own app too, and a
    window cut to a shape counts by its whole rectangle.
  - The X server is held (`GrabServer`) from the first look at the window
    to the last byte of its pixels, so no window can come, go, move or
    change size between the check and the read. Every other X program
    waits meanwhile: on Xvfb, release build, 0.25 to 0.85 ms for a window
    of 300x200 and 2.5 to 10 ms for one of 1280x1024 (fastest and slowest
    of 200). Not measured on a real desktop, where a large window under a
    busy server may hold it longer.
  - Read in unit tests only, on no server: 24 bits a pixel, the most
    significant byte first, blue before red. Read nowhere: depths 30, 16
    and 8, which answer `unsupported`.
  - Not run: more than one display, a display that does not start at
    0,0, a desktop with `Xft.dpi` set, a display larger than the bound.
  - The bound on a picture is a constant and not a setting. The picture
    arrives in one reply; each wait for a piece of it is within
    `limits.request_millis`, and the read as a whole has no limit of its
    own.
  - `offhand doctor` on Linux checks what acting needs (XTEST, XInput 2.1,
    the stop-key watch, XWayland, the window list, and the accessibility
    bus acting behind goes through), in words its golden files hold; it is
    silent about pictures.

  Open from the listing:
  - The process behind a window is the one the window's own app wrote in
    `_NET_WM_PID`, so an app can name another process, a window of an app
    on another machine or in a sandbox names a process id that means
    something else here, and a window with none can be listed and never
    read. The X-Resource extension gives the id the server itself knows.
    Nothing in std keeps a process id from being given out again while it
    is read, as an open process handle does on Windows (a pidfd would, at
    the cost of a dependency or `unsafe`); the start time is read twice
    around the name instead.
  - Every window the window manager manages is listed, in the order they
    were first shown: a panel or a desktop window too, and not front to
    back as on Windows.
  - The X connection is a local Unix socket only, with a timeout on each
    wait. offhand reads `DISPLAY` itself and takes a display with no host,
    or the host `unix`: it opens `/tmp/.X11-unix/X<n>`, or the abstract
    socket of the same name when that file is absent, and nothing falls
    back to TCP. A `DISPLAY` that names a host is refused with
    `unsupported`, `localhost` too, so a display forwarded over SSH is not
    listed. Each single wait for the server ends after
    `limits.request_millis` with `io`, and that is all the limit bounds.
    Still open:
    - The connecting itself has no limit, since std has none for a Unix
      socket, so a server whose queue of new connections is full is waited
      for.
    - An answer that arrives slowly, a byte at a time, starts a new wait
      with each byte, so a whole answer, and the command that asked for
      it, has no bound.
    - With no socket file there, offhand tries the abstract socket of the
      same name, and sends the X authority cookie it holds for that
      display to whatever process listens there. Any process of this
      computer can listen at that name while no X server does. That is a
      matter between the users of one computer and not a network one:
      nothing leaves the computer.
    - No real X server has been reached through its abstract socket, only
      a test's own listener.
  - With neither `DISPLAY` nor `WAYLAND_DISPLAY` set, the error says that
    no X11 display was found and names `DISPLAY`, with the code
    `unsupported`; a `DISPLAY` that is not valid UTF-8 is refused by name,
    as set and not readable, with `io`. No test that runs by default
    reaches the display of the computer it runs on: the tests that start
    the binary on a command that looks for a display, `tests/doctor.rs`
    and `tests/mcp_read_only.rs` among them, take `DISPLAY` and
    `WAYLAND_DISPLAY` away from it, and `tests/linux_local.rs` names
    displays that have no X server. The whole workspace, run in WSL under
    a virtual X server that logged every connection, opened none. Only
    the ignored display tests connect, eight since the reading came, to
    the display `DISPLAY` names where they are run, which is to be a
    virtual one; five of them ask the accessibility bus of the session
    bus they are run under too, which is to be a session bus of its own
    (`dbus-run-session`). No test that runs by default reaches a session
    bus: the ones that speak D-Bus speak to a listener of their own.
- The app window: the project's owner picked Slint on 2026-12-18, and the
  Decisions table holds the pick. Research that day built nine trial
  windows on Windows 11, as windows-gnu builds with offhand's release
  profile. What follows is what it found that day, measured unless marked.
  Slint 1.19.1, published 2026-11-24: 249 crates added, an executable of
  12.3 MB, a window 0.62 s and 0.34 s after start in two runs, 117 to
  128 MB of memory; a tray icon built in for Windows, macOS and Linux
  (there over D-Bus); line edit, switch, combo box, tabs, table and spin
  box; screen-reader support through AccessKit, on by default; Fluent and
  Cupertino styles; no breaking release series in 24 months. From its
  source: text shaping and bidirectional text through parley, and no
  property that mirrors a layout was found. Its licence is GPL-3.0, its
  royalty-free licence or a paid one. egui 0.38.1: a permissive licence,
  5.9 MB with the `glow` renderer, no bidirectional text (its source says
  so), 8 breaking releases in 24 months. wry with tao, a web view:
  0.76 MB, and it needs the system web view, helper processes and an HTML
  and JS codebase, and pulls the banned `http` crate. iced has no
  screen-reader support. A window written against each OS's own API
  passes `deny.toml` with no new crate and means three separate windows.
  The crate `app` was started on 2026-12-23 with Slint 1.19.1, and its first
  window is the panel: 11.6 MB, 0.06 s to its window and 37 MB of memory with
  the software renderer (6 runs, windows-gnu). Settled with it: the licences
  and the ban on `async-io` differ in `app/deny.toml` alone, crate by crate,
  and no advisory is ignored; Slint is named in the About screen and in
  `README.md`. Arabic window titles and scaling of 150 and 200 percent were
  seen in pictures of it. Still open:
  - The overlay of guide mode is not built with the toolkit. The research
    found no flag on X11 that keeps a window out of screen captures, so
    there offhand must hide or skip its own overlay when it captures.
  - Not checked: nothing was run by hand on Linux or macOS; the tray, the
    overlay and a real screen reader.

- XWayland: is the keyboard and pointer of an X client blind while a
  native Wayland window has them? offhand refuses the stop-key watch and
  the person's input watch on an X server that announces the extension
  `XWAYLAND`, and so posts nothing there, because that is believed and not
  verified. The test that settles it needs a person at a Wayland desktop
  (not a virtual one): on that session, with `DISPLAY` naming its
  XWayland, start an X client that polls `QueryKeymap` every 10 ms and
  selects XInput 2.1 raw key, button and motion events of the master
  devices, focus a native Wayland window (a terminal or a text editor that
  runs without `GDK_BACKEND=x11`), and press and release a key, click, and
  move the mouse there; then do the same over an X11 window. If the first
  shows presses the second shows too, drop the refusal in `xwayland`; if
  it shows none, the refusal stays. Until then it stays. The check also
  takes an older Xwayland that does not announce the extension for an X
  server.
