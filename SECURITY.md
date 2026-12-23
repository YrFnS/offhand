# Security

offhand lets an AI agent act on a person's desktop. Its safety rules
([`AGENTS.md`](AGENTS.md), Safety) are what stand between that agent and the
person's files, accounts and money, so a way around one of them is a
vulnerability.

## Reporting a vulnerability

Report it in private, not in a public issue or pull request: open the
repository's [Security tab](https://github.com/YrFnS/offhand/security) and
choose "Report a vulnerability".

Say which version (`offhand version`) and system, the mode (dry-run,
background, auto or drive), the entry point (the command line, `offhand mcp` or
`offhand run`), what you did and what happened. A command line or a short
script that shows it is the most useful part.

## In scope

- **The safety gate.** An action that reaches the desktop without passing the
  gate, in any mode and from any entry point.
- **Confirmations.** Sending, deleting, paying or entering credentials without
  the yes of a person at the machine; a yes that an MCP caller, a model's
  reply or text on the screen can give.
- **`open`.** An app or an address that `open` starts where the gate should
  have refused or asked.
- **The stop key and the pause.** A stop that does not stop, a key or button
  left held after one, a stop or pause that the agent can lift.
- **The MCP server.** A tool that does more than the session's mode allows; a
  `--read-only` server that changes something.
- **The config file.** The agent offhand serves can write it, so a setting
  that turns a safety rule off, in place of tuning it, is a vulnerability.
- **Password fields.** A value that is read, logged or sent.
- **The network.** Any connection offhand opens beyond the sockets of the
  same computer that the README's Privacy section names.

Not in scope: what an agent does on the computer without offhand, and a
dependency's own vulnerability that offhand's use of it does not reach
(report that to the dependency).

## Versions that get fixes

offhand is pre-alpha. A fix goes into `main` and the next release. Only the
latest release is fixed; no older one gets a patch.

## What to expect

offhand is a small project with no security team and no promised response
time. A report is read and answered in the advisory it opens. A confirmed
vulnerability is fixed before its details are made public, and the advisory
names the reporter unless they ask that it does not.
