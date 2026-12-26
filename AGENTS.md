# AGENTS.md

Rules for every agent and contributor in this repository. Open work is in the
[issues](https://github.com/YrFnS/offhand/issues); [`PLAN.md`](PLAN.md) holds the
order of work, the decisions and what works on each system.

offhand is a desktop-control tool that an AI agent drives on Windows, Linux
and macOS: its CLI and MCP server are one self-contained Rust binary, and the
app window (`app/`) is a second program. It ships no model
and no hosted service. The brain is the user's own harness or API key.

## Scope

- New work starts as an issue: a fault, a feature, a choice for the owner or a
  test nobody has run. It says what is wrong or missing and when it is done.
  Code comes second, and its pull request names the issue it closes.
- Take issues in the order that "Order of work" in `PLAN.md` gives while it has
  a step open, and otherwise by milestone: Now, Next, Later.
- A gap in a safety rule never becomes a public issue. It goes to a private
  security advisory ([`SECURITY.md`](SECURITY.md)).
- A feature's issue, and its row in `PLAN.md` once it is built, names the
  reference project it came from.
- A limit that is no fault, because of the design, the system or an app, goes in
  [`docs/limits.md`](docs/limits.md).

## Self-contained

- Each program offhand ships runs with no other app installed: no Python,
  Node, runtime or helper process beyond offhand's own programs. The CLI and
  MCP binary depends on no window toolkit; the app window depends on the CLI
  and the config file, never the other way round. Optional integrations (the
  user's harness, a local model server) are detected at run time, and
  `offhand doctor` reports the missing ones.
- Prefer std and the OS bindings already in `Cargo.toml`. A new crate gets a
  one-line reason in the commit that adds it, at the newest stable version on
  crates.io that day.

## Platforms

- A platform claim needs a run on that platform. `PLAN.md` records each
  feature per OS as `works` (someone ran it there), `compiles` (CI built it,
  nobody ran it) or `none`.
- `PLAN.md` holds built features only. A row says in one line what the feature is
  and its state per OS. The account of a run (commands, counts, timings, what was
  not run) goes in the pull request that makes the claim, and what is left to do
  or to try becomes an issue.
- A claim that compares offhand with another tool, on speed, cost or right
  answers, needs a run of `benchmarks/` that is committed there with what
  offhand lost.
- Fix behaviour through accessibility roles and capabilities, so the fix holds
  for every app. A branch keyed on one app's name, window title or layout is a
  bug.

## Code

The compiler and the test suite enforce these. A rule they cannot enforce yet
is checked in review.

- **Layers.** Three kinds of crate: `core` (grammar, safety gate, session,
  protocol; no OS code, no `unsafe`), one platform crate per OS that
  implements core's `Platform` trait, and the `offhand` binary (CLI and MCP)
  that wires one platform to core. Around that one stands the C library
  (`crates/c`), which only hands C's pointers to a session of its server
  (`inside`). Dependencies point inward: core depends on neither a platform
  crate nor the binary. Module names follow the areas in `PLAN.md`.
- **One file, one job, 400 lines.** The cap covers every `.rs` file. Tests
  live in a sibling `<name>_tests.rs`.
- **One feature, one module, one registration line.** Deleting the module and
  its line removes the feature, and the compiler lists what else referred to
  it.
- **Exhaustive matches on our own enums.** List every variant, so a new
  command, mode or error code stops the build at each place that must handle
  it.
- **A trait needs two real implementations.** With one, call the type
  directly.
- **Contracts are golden-tested:** the command grammar, JSON output and error
  codes, MCP tool schemas and config keys. A changed golden file is a breaking
  change, and its commit says so.
- **Core runs against a fake platform in tests.** A bug fix lands with the
  test that failed before it.
- **Held input is always released.** Keys and buttons go down through a guard
  that releases them on every exit path, panics included. Shipped code returns
  errors with a stable code; an `expect` states why the case cannot happen,
  and bare `unwrap` stays in tests.
- **`unsafe` lives in platform crates and the C library,** each block under a
  `SAFETY:` comment naming the invariant it relies on.
- **Remove whole.** A removed feature takes its code, tests, `PLAN.md` row and
  docs in the same commit.

## Modes

- **dry-run** prints the actions and posts nothing. It is the CLI default.
- **background** acts on one bound app through accessibility actions and
  leaves the user's pointer, focus and clipboard alone. On a desktop of its
  own, which a run chooses in place of the user's, it also opens its apps
  there. There it also sends a click that no accessibility action performs,
  the wheel, a drag, typed text and keys to an app's window as posted
  messages. An action it cannot perform that way is refused with
  `needs_drive`. On either desktop a button, a menu item or a toolbar item of a
  Windows Forms app is pressed by the messages of a click, because the
  accessibility action keeps the app from answering while a dialog is open.
- **auto** runs each line as background mode does where that can do it, and as
  drive mode does where background mode would answer `needs_drive`. The way
  of a line is chosen before anything is done, and the result says which it
  was. The setting `drive.allow` decides whether it may use real input:
  `always`, the default the owner chose on 2026-12-23, `ask`, once in a
  session, or `never`. It approves no risky step. On the agent's own desktop
  auto is background mode. Background mode itself never uses real input,
  whatever the setting says.
- **drive** posts real mouse and keyboard input. The user opts in per session.

## Safety

Safety outranks speed and binary size.

- Every action passes the safety gate before the executor, in every mode and
  from every entry point.
- Sending, deleting, paying and entering credentials wait for a confirmation
  that only a person at the machine can give. An MCP caller cannot confirm.
  A yes is for one line. The one that may last is to a button whose only risk
  is that it sends, when the person says so in a question of its own:
  `safety.send_minutes`, the owner's choice of 2026-12-26. They may give that
  one ahead with `offhand allow`. No file holds a yes: an agent could write it.
- Esc twice stops everything and releases held keys and buttons. The user's
  own mouse or keyboard input pauses the session.
- Of several agents on one computer, a window belongs to the first that acts
  on it, until its session ends or is stopped. An agent that is not in their
  list reads and does not act. A session that `offhand stop` ended stays
  ended, whatever the agent does.
- On a desktop of its own, background mode posts input only while the user is
  shown that desktop: a setting can turn the view off, and posted input goes
  with it.
- Password field values stay unread, unlogged and unsent.
- No telemetry. Screen content and text leave the machine only to the provider
  the user configured.

## Configuration

Anything a user could want changed (hotkeys, timeouts, limits, provider URLs,
model names) is a setting with a default in the config file. The rules under
Safety are not settings: a setting may tune one of them (which words count as
risky, which key stops, how long a question waits) and none turns one off,
because the agent that offhand serves can edit the config file.

## Borrowed code

Code copied from another project keeps its license header and gets a `NOTICE`
entry naming the project, license and files. Sources we may copy from:
agent-desktop (Apache-2.0), DeskDive (MIT OR Apache-2.0), Freefall (MIT),
Glide (MIT), and the Arabic letters of X.Org's 10x20 font (public domain).
From PandaDive take ideas only; its license adds an attribution requirement.

## Gates

Before every commit: `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets --locked -- -D warnings` and
`cargo test --workspace --locked`. New logic (a parser, a gate rule, a
protocol message) ships with its test. `benchmarks/` has tests of its own,
which CI does not run: run them before a change there (its `README.md`).

`app/` is a workspace of its own, which those do not reach. For a change in it,
run there: `cargo fmt --check`,
`cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked`.

CI runs the same three on Windows, Linux and macOS, those of `app/` on Windows
and Linux, plus `cargo deny check` (the dependency policy in `deny.toml` and
`app/deny.toml`) and `scripts/check-commits.sh` (the Git
rules below). Its Ubuntu job also runs the tests that need an X server, on a
virtual one (Xvfb), and one job runs the Windows tests that need a desktop, with
`scripts/windows-desktop-tests.sh`. That script names the ones left for a person
to run before a release. `main` takes changes only through a pull request with
CI green.

## Git

- Conventional commits, one focused change each. Branches are `<type>/<slug>`,
  with a commit type that `scripts/check-commits.sh` takes, such as
  `feat/<slug>` or `docs/<slug>`.
