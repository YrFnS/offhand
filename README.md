# offhand

Let an AI agent use your computer while you keep using it.

offhand is a small, self-contained desktop-control tool for Windows, Linux and
macOS. Your own agent (Claude Code, Codex, Gemini CLI, OpenCode or anything
else that speaks MCP) reads the screen through the accessibility tree and acts
through offhand. No bundled model, no account, no hosted service.

**Status: pre-alpha. Nothing works yet.** See [`PLAN.md`](PLAN.md).

## Modes

- **dry-run**: shows what would happen and does nothing.
- **background**: works inside one app while your mouse and keyboard stay
  yours.
- **drive**: takes the real mouse and keyboard.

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
