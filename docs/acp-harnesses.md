# Harnesses and the Agent Client Protocol

The Agent Client Protocol (ACP) is how an editor or another client drives a
coding agent. This list says which harnesses spoke it on 2026-12-28: as the
agent that is driven, as the client that drives, or through an adapter,
which is a separate program to install. "Not listed" means that the protocol's
own list of [agents](https://agentclientprotocol.com/get-started/agents), 61
that day, or of [clients](https://agentclientprotocol.com/get-started/clients)
did not name the harness, which is no proof that it cannot. Those two lists
hold more than was checked here, and a row says "not confirmed" where the
harness's own page could not be read.

| Harness | As agent | As client | Read at | Read on |
| --- | --- | --- | --- | --- |
| Claude Code | Through an adapter: `claude-agent-acp`, built on the Claude Agent SDK. The request to build it in was closed as not planned on 2026-02-09 | Not listed | [adapter](https://github.com/agentclientprotocol/claude-agent-acp), [request](https://github.com/anthropics/claude-code/issues/6686) | 2026-12-28 |
| Codex CLI | Through an adapter: `codex-acp`, which starts the Codex App Server. A request to build it in was open | Not listed | [adapter](https://github.com/agentclientprotocol/codex-acp), [request](https://github.com/openai/codex/issues/30052) | 2026-12-28 |
| OpenCode | Yes: `opencode acp`, over standard input and output | Not listed | [OpenCode's page](https://opencode.ai/docs/cli/acp/) | 2026-12-28 |
| Cursor | Yes by the protocol's registry: `cursor-agent acp`. Not confirmed from Cursor's own page, which led to Grok Build's that day | Not listed by itself: the protocol's list names an extension by others for it | [registry entry](https://github.com/agentclientprotocol/registry/blob/main/cursor/agent.json), [clients](https://agentclientprotocol.com/get-started/clients) | 2026-12-28 |
| Gemini CLI | Yes: `gemini --acp`, over standard input and output | Not listed | [Gemini CLI's page](https://geminicli.com/docs/cli/acp-mode/) | 2026-12-28 |
| Goose | Yes: `goose acp` over standard input and output, `goose serve` over HTTP and WebSocket | Yes: it asks Claude Code and Codex through their adapters (`claude-acp`, `codex-acp`) | [commands](https://github.com/aaif-goose/goose/blob/main/documentation/docs/guides/goose-cli-commands.md), [providers](https://github.com/aaif-goose/goose/blob/main/documentation/docs/getting-started/providers.md) | 2026-12-28 |
| Zed | Not listed | Yes: its external agents run over ACP | [Zed's page](https://zed.dev/docs/ai/external-agents) | 2026-12-28 |
| GitHub Copilot CLI | Yes, in public preview: `copilot --acp --stdio`, or `--port` for TCP | Not listed | [GitHub's page](https://docs.github.com/en/copilot/reference/copilot-cli-reference/acp-server) | 2026-12-28 |
| Grok Build | Yes: `grok agent stdio` | Not listed | [Grok Build's page](https://docs.grok.com/build/cli/headless-scripting#acp) | 2026-12-28 |
| Kiro CLI | Yes: `kiro-cli acp` | Not listed | [Kiro's page](https://kiro.dev/docs/cli/acp/) | 2026-12-28 |
| Junie CLI | Yes: `junie --acp true` | Not listed | [Junie's page](https://junie.jetbrains.com/docs/junie-cli-acp.html) | 2026-12-28 |
| Hermes Agent | Yes: `hermes acp`, over standard input and output | Not listed | [Hermes Agent's page](https://hermesagent.com/docs/user-guide/features/acp) | 2026-12-28 |
| Pi | Through an adapter: `pi-acp`, which starts `pi --mode rpc` | Not listed | [adapter](https://github.com/svkozak/pi-acp) | 2026-12-28 |
| JetBrains IDEs | Not listed | Yes: AI Assistant runs external agents over ACP | [JetBrains' page](https://www.jetbrains.com/help/ai-assistant/acp.html) | 2026-12-28 |
