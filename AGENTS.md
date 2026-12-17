# AGENTS.md

Rules for every agent and contributor in this repository. [`PLAN.md`](PLAN.md)
holds what to build and in what order.

offhand is a desktop-control tool that an AI agent drives: one self-contained
Rust binary for Windows, Linux and macOS, reached as a CLI and an MCP server.
It ships no model and no hosted service. The brain is the user's own harness
or API key.

## Scope

- Build what `PLAN.md` lists, in tier order. A new idea becomes a `PLAN.md`
  entry first and code second.
- Every feature in `PLAN.md` names the reference project it came from.

## Self-contained

- The binary runs with no other app installed: no Python, Node, runtime or
  helper process. Optional integrations (the user's harness, a local model
  server) are detected at run time, and `offhand doctor` reports the missing
  ones.
- Prefer std and the OS bindings already in `Cargo.toml`. A new crate gets a
  one-line reason in the commit that adds it, at the newest stable version on
  crates.io that day.

## Platforms

- Core logic (grammar, safety gate, MCP, session) is OS-free and compiles on
  all three systems. OS code sits behind one `Platform` trait, one module per
  OS.
- A platform claim needs a run on that platform. `PLAN.md` records each
  feature per OS as `works` (someone ran it there), `compiles` (CI built it,
  nobody ran it) or `none`.
- Fix behaviour through accessibility roles and capabilities, so the fix holds
  for every app. A branch keyed on one app's name, window title or layout is a
  bug.

## Modes

- **dry-run** prints the actions and posts nothing. It is the CLI default.
- **background** acts on one bound app through accessibility actions and
  leaves the user's pointer, focus and clipboard alone. An action it cannot
  perform that way is refused with `needs_drive`.
- **drive** posts real mouse and keyboard input. The user opts in per session.

## Safety

Safety outranks speed and binary size.

- Every action passes the safety gate before the executor, in every mode and
  from every entry point.
- Sending, deleting, paying and entering credentials wait for a confirmation
  that only a person at the machine can give. An MCP caller cannot confirm.
- Esc twice stops everything and releases held keys and buttons. The user's
  own mouse or keyboard input pauses the session.
- Password field values stay unread, unlogged and unsent.
- No telemetry. Screen content and text leave the machine only to the provider
  the user configured.

## Configuration

Anything a user could want changed (hotkeys, timeouts, limits, provider URLs,
model names) is a setting with a default in the config file.

## Borrowed code

Code copied from another project keeps its license header and gets a `NOTICE`
entry naming the project, license and files. Sources we may copy from:
agent-desktop (Apache-2.0), DeskDive (MIT OR Apache-2.0), Freefall (MIT),
Glide (MIT). From PandaDive take ideas only; its license adds an attribution
requirement.

## Gates

Before every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D
warnings`, `cargo test`. New logic (a parser, a gate rule, a protocol message)
ships with its test.

## Git

- Conventional commits, one focused change each. Branches are `feat/<slug>`,
  `fix/<slug>` or `chore/<slug>`.
- Commits and pull requests carry no AI attribution: no `Co-Authored-By`
  trailer naming a model, no "Generated with" line.
