# What the vendors say of a harness that offhand starts

`offhand run` can take a vendor's command line tool for its model. With
`[harness] name = "claude"`, `"codex"` or `"opencode"` in the config file it
starts that program on this computer and reads its answer. The program asks
its service on the account it is signed in to, which may be a subscription.
[Issue 195](https://github.com/YrFnS/offhand/issues/195) asks whether each
vendor's terms allow that. This page holds what the vendors' own terms and
documentation said on 2026-12-30. It decides nothing.

The rows are in this page's own words, and one of them quotes: read the page a
row names before you rely on the row. "Silent" means that no page read here
speaks of the matter. "Unclear" means that a page speaks of it and can be read
two ways. No blog and no forum was taken for a source.

## Claude Code (`claude`)

| Asked | What the page says | Read at | Read on |
| --- | --- | --- | --- |
| Which terms hold | The Consumer Terms for a Free, Pro, Max or Ultra plan. The Commercial Terms for a Team or Enterprise plan and for an API key | [Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance) | 2026-12-30 |
| A mode with nobody at the keyboard | Yes: `claude -p`, on a page about running Claude Code programmatically, for scripts and CI. The Agent SDK is the same as a library, and its page tells a program in another language to run the CLI as a child process with `-p` | [Run Claude Code programmatically](https://code.claude.com/docs/en/headless), [Agent SDK](https://code.claude.com/docs/en/agent-sdk/overview) | 2026-12-30 |
| Automated use in the terms of a plan | The Consumer Terms, effective 2025-10-08, forbid in section 3 access "through automated or non-human means, whether through a bot, script, or otherwise", except with an API key or where Anthropic explicitly permits it. Whether the documented `-p` is such a permission: unclear | [Consumer Terms](https://www.anthropic.com/legal/consumer-terms) | 2026-12-30 |
| The sign-in of a plan and other programs | It is meant for ordinary use of Claude Code and of Anthropic's own apps. A developer who builds a product on Claude, the Agent SDK included, should use an API key. A third-party developer may not offer the Claude.ai sign-in in their own app, send requests through a person's Free, Pro, Max or Ultra plan for them, or collect or pass on their sign-in tokens. The same section says that this does not stop a person from signing in to the unmodified Claude Code with their own subscription. Neither sentence names a program that starts the person's own `claude`: unclear. The list of plans that requests may not be sent through leaves out Team and Enterprise: silent | [Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance), under its heading on authentication and credential use | 2026-12-30 |
| Claude Code run by another product | Unless agreed otherwise, the maker of a product that preinstalls or runs Claude Code agrees to the Commercial Terms, leaves the program as published with every way to sign in, and does not pay for, resell or stand between a user and their usage. Each user signs in with their own key, plan or cloud account and is billed directly. Its examples are hosted sandboxes and agent infrastructure. Whether a program on the person's own computer is such a product: unclear | [Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance), under its heading on Claude Code in the products of customers | 2026-12-30 |
| The usage policy | The Usage Policy, effective 2026-12-08, counts as abuse of the platform to resell, proxy or otherwise give access to Claude by unauthorized means, and names services that send requests through consumer subscriptions or misstate which product or client is used | [Usage Policy](https://www.anthropic.com/legal/aup) | 2026-12-30 |
| A plan against an API key | Signed in with a plan, `claude -p`, the Agent SDK and third-party apps draw from the plan's limits. A change to that was announced and was paused on 2026-06-15, with nothing changed for the time being. With `-p`, an `ANTHROPIC_API_KEY` in the environment is always used in place of the plan, at the prices of the API. `--bare`, which does not use the sign-in of a plan, is to become the default of `-p` in a later release | [Help Center](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan), [Authentication](https://code.claude.com/docs/en/authentication), [Run Claude Code programmatically](https://code.claude.com/docs/en/headless) | 2026-12-30 |
| Limits or bans named | The advertised limits of Pro, Max and Ultra assume ordinary use by one person of Claude Code and the Agent SDK. Anthropic may enforce the rules of the sign-in without notice, and may suspend or end access for a breach of the terms. A limit or a ban for `-p` by name: silent | [Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance), [Consumer Terms](https://www.anthropic.com/legal/consumer-terms) | 2026-12-30 |

## Codex CLI (`codex`)

OpenAI's pages for Codex at `developers.openai.com/codex` led to
`learn.chatgpt.com/docs` that day.

| Asked | What the page says | Read at | Read on |
| --- | --- | --- | --- |
| Which terms hold | Signed in with a ChatGPT account: the ChatGPT Terms of Use and Privacy Policy, or the agreement of a business plan. The page says so of the data shared between Codex and ChatGPT. The source of the program is under Apache-2.0 | [Help Center](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan), [repository](https://github.com/openai/codex) | 2026-12-30 |
| A mode with nobody at the keyboard | Yes: `codex exec`, for scripts and CI, which uses the saved sign-in unless it is given another. The Codex SDK starts local Codex from a program, and its page names building Codex into your own application among its uses | [Non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode), [Codex SDK](https://learn.chatgpt.com/docs/codex-sdk) | 2026-12-30 |
| On a plan | The table of features lists the SDK, `codex exec` and scripted work as available on ChatGPT Plus, Pro, Business, Enterprise and Edu, and with an API key | [Pricing](https://learn.chatgpt.com/docs/pricing) | 2026-12-30 |
| A plan against an API key | OpenAI's page on signing in recommends an API key for programmatic work with the CLI, such as CI, and calls it the default for automation. A key is billed at the prices of the API and not from the plan. CI on a ChatGPT sign-in is an advanced path for trusted private runners, and its page says not to use it for public or open-source repositories | [Authentication](https://learn.chatgpt.com/docs/auth), [Non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode) | 2026-12-30 |
| Use by another program | The path OpenAI names for another app to use a person's ChatGPT plan is Sign in with ChatGPT: the person grants the app the use of the plan and can cap it. It is documented for open-source and locally hosted apps, and a paid or remotely hosted app is sent to a form. An app that signs in through the Codex App Server may go on if it is local or open source, and that way was never permitted for commercial or hosted services. A program that starts `codex exec` on the person's saved sign-in: silent | [Sign in with ChatGPT](https://learn.chatgpt.com/docs/sign-in-with-chatgpt), [for open-source apps](https://developers.openai.com/siwc/token-sharing-open-source), [Codex App Server](https://learn.chatgpt.com/docs/app-server) | 2026-12-30 |
| Automated use in the terms | The Terms of Use, effective 2026-01-01, forbid extracting data or output automatically or programmatically, and getting around rate limits or restrictions. Whether reading the answer of OpenAI's own `codex exec` is such extracting: unclear | [Terms of Use](https://openai.com/policies/terms-of-use/) | 2026-12-30 |
| Limits or bans named | Codex on a plan counts toward the limits of the plan, of five hours and of a week on some plans. OpenAI may suspend or end access for a breach of the terms. A limit or a ban for scripted use on a plan: silent | [Help Center](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan), [Terms of Use](https://openai.com/policies/terms-of-use/) | 2026-12-30 |

## OpenCode (`opencode`)

| Asked | What the page says | Read at | Read on |
| --- | --- | --- | --- |
| Which terms hold | The program is open source under the MIT license. OpenCode's Terms of Use, effective 2026-11-25, cover its website, its paid models and its hosted software, and say that its open source software that is not hosted is under the license of its repository alone | [Terms of Use](https://opencode.ai/legal/terms-of-service), [repository](https://github.com/anomalyco/opencode) | 2026-12-30 |
| A mode with nobody at the keyboard | Yes: `opencode acp`, which a client starts as a child process and speaks the Agent Client Protocol with over standard input and output, and `opencode run`, for scripts and CI | [ACP](https://opencode.ai/docs/cli/acp/), [CLI](https://opencode.ai/docs/cli/) | 2026-12-30 |
| Which account answers | The one the person connected in OpenCode: OpenCode's own credits or its Go subscription, an API key, or the plan of another vendor. The page names a ChatGPT plan, a Claude plan through Claude Code on the computer, Google AI Ultra and Copilot. OpenCode's terms send the person to the terms of that provider | [Providers](https://opencode.ai/docs/providers/), [Terms of Use](https://opencode.ai/legal/terms-of-service) | 2026-12-30 |
| Automated use of OpenCode's paid services | They are for the person's own internal use and not for the benefit of a third party. The terms forbid extracting data or output automatically or programmatically, and giving an account, a key or credits to a third party without OpenCode's written approval. Whether answers read by the program that started OpenCode are extracted in that sense: unclear | [Terms of Use](https://opencode.ai/legal/terms-of-service) | 2026-12-30 |
| The Go subscription and other clients | Go is meant for OpenCode and for other coding agents that send requests of the same kind. A client should send the traffic typical of a coding agent, and traffic is watched for abuse. Whether turns that drive a desktop are such traffic: unclear | [Go](https://opencode.ai/docs/console/go/) | 2026-12-30 |
| Limits or bans named | Go has limits for five hours, for a week and for a month. A breach of the restrictions in the terms is a ground for ending access. A limit or a ban for a client that starts `opencode acp`: silent | [Go](https://opencode.ai/docs/console/go/), [Terms of Use](https://opencode.ai/legal/terms-of-service) | 2026-12-30 |

## A reading, and no legal advice

This is one reading of the rows above, by no lawyer. A vendor may read its own
terms another way, and only the vendor can say.

**Plainly allowed.**

- Starting OpenCode itself: the program is under the MIT license, and
  `opencode acp` is documented for a client that starts it as a child process.
- Codex with the person's own API key, by the documentation: OpenAI's page
  recommends a key for programmatic work with the CLI, and the page of the
  Codex SDK names building Codex into your own application. The agreement
  that holds for a key was not read here.

**Plainly not.** Nothing that offhand does was found forbidden by name. What
the pages forbid by name, offhand does not do: it takes no sign-in token of a
plan, offers no vendor's sign-in of its own, signs in through no app server
and passes for no other client. It starts the vendor's own program at its path
and reads what that prints.

**Open.**

- Claude Code on a Free, Pro, Max or Ultra plan. For it: `-p` is documented
  for scripts, the Help Center counts `claude -p` and third-party apps against
  the plan, and the legal page does not stop a person from signing in to the
  unmodified program with their own subscription. Against it: the Consumer
  Terms on automated access, the legal page's rule that developers of products
  use an API key and send no requests through a plan for their users, and the
  line of the Usage Policy on services that do. The legal page names a contact
  for questions about permitted ways to sign in.
- Claude Code with the person's own API key. The legal page names the key as
  the way for developers of products, billed to the owner of the key. Open is
  only whether offhand is a product that runs Claude Code, whose maker then
  agrees to the Commercial Terms.
- Codex on a ChatGPT plan. For it: the table of features lists `codex exec`
  and scripted work on the plans, and `codex exec` uses the saved sign-in.
  Against it: the way OpenAI names for another app to use a plan is Sign in
  with ChatGPT, and no page speaks of a program that starts `codex exec`.
- OpenCode with a plan behind it. The open point is that of the plan's vendor:
  the two above for a Claude or a ChatGPT plan, and for Go whether offhand's
  turns are the traffic Go is meant for.

## What offhand does today

No harness is on by default, and only the config file names one. The default
of `harness.name` is `none` (`crates/core/src/config/harness.rs:54` and `:169`),
`offhand run` takes the harness from the config file alone
(`crates/offhand/src/run/asked.rs:55`), and no option of its command line names
one (`crates/offhand/src/args/run.rs:13`). The old plan wanted this question
answered before a second harness; the setting takes three.

| Harness | By default | Turned on by | Started as | Where |
| --- | --- | --- | --- | --- |
| Claude Code | Off | `[harness] name = "claude"` | `claude -p`, with none of its tools, no MCP server, no settings file and offhand's rules for its whole system prompt. With `harness.standby`, on by default, the program for the next reply is started ahead | `crates/offhand/src/run/harness.rs:114`, `crates/offhand/src/run/claude.rs:38`, `crates/offhand/src/run/standby.rs:47`, `crates/core/src/config/harness.rs:179` |
| Codex CLI | Off | `[harness] name = "codex"` | `codex exec --json`, with the person's settings and rules left out and a sandbox that writes nothing | `crates/offhand/src/run/harness.rs:115`, `crates/offhand/src/run/codex.rs:60` |
| OpenCode | Off | `[harness] name = "opencode"` | `opencode acp`, once for a run, with every tool denied through OpenCode's own settings | `crates/offhand/src/run/acp.rs:67` and `:87` |

offhand chooses no account. It finds the program in a folder of `PATH`
(`crates/offhand/src/run/harness.rs:166`), hands it no credential and takes
none out of its environment, so the program asks on the sign-in or the key it
finds there. The config file has no setting that tells a plan from a key.

[`PLAN.md`](../PLAN.md) records Claude Code and Codex as the model as run on
Windows and Linux, and OpenCode as built and not yet run against a real
OpenCode.

Not tried: whether starting `claude` with no settings file
(`crates/offhand/src/run/claude.rs:43`) leaves out a way to sign in that a
settings file names, which the row "Claude Code run by another product" would
count as a restriction.

## What was read, and what was not

Every page a row names was reached on 2026-12-30. Also read, and silent on
this matter: OpenAI's Service Terms, whose section on Codex speaks only of the
licenses of generated code, and OpenAI's Usage Policies. Anthropic's Commercial
Terms were searched for the matter and not read whole. Not read: the agreements
of the business plans of either vendor, and the terms of the other providers
that OpenCode can be connected to.
