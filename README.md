<h1 align="center">katana-chat-ui</h1>

<p align="center">
  Host-agnostic AI chat UI foundation with provider-neutral integration contracts.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/crates/v/katana-chat-ui" alt="Latest katana-chat-ui on crates.io">
</p>

<p align="center">
  <a href="https://katana-series.katana-projects.org/series/chat-ui/">Official website</a>
</p>

---

## Status

See the [published packages](https://crates.io/crates/katana-chat-ui) and
[release history](https://github.com/yukiyukiyukihiro/katana-chat-ui/releases).
KCU shares a single KUC chat surface across egui, Floem, and GPUI. It includes
the chat state, input draft, attachments, safe Markdown subset, theme tokens,
icon overrides, text catalog, vendor capabilities, and output handoff.

KCU 0.5.1 uses KUC 0.9.3 and supports Floem 0.3 through the optional Floem adapter.
Applications that pass signals or mount views should follow the
[Floem migration guide](docs/migration-0.5.md). See the [0.4 guide](docs/migration-0.4.md)
for the shared KUC types and the opt-in ACP v2 Preview API.
Existing provider connections continue to use ACP v1. See the
[compatibility record](docs/acp-compatibility.md) for provider-specific checks.

## Why

LLM vendors keep diverging on UI affordances (tool calls, citations, file
attachment, streaming token shapes, account usage, permissions, and thinking
levels). Embedding per-vendor UI inside each host application would force
re-work each time a new vendor is added.

This repository keeps the chat surface and the agent transport behind neutral
contracts. The working tree includes an ACP v1 stdio transport backed by the
official Rust SDK, provider-neutral types, and a direct Ollama provider.
The transport negotiates capabilities and supports session prompts, streaming,
model configuration, cancellation, and permission responses. Full provider and
host acceptance verification is still in progress. Providers without ACP support use a secure direct
connector boundary that does not store secrets in plain settings files.

## Crates

- `katana-acp-client` — provider-neutral client types, ACP v1 stdio transport,
  opt-in ACP v2 Preview text sessions, explicit content encoding, and a direct Ollama provider. No UI dependency.
- `katana-chat-ui` — framework-neutral chat state, input contract, Markdown
  subset, theme/icon tokens, i18n text catalog, vendor UI capability surface,
  usage surface, output handoff contract, and render model. No UI framework
  dependency.
- `katana-chat-ui-egui` — egui adapter for the shared KUC chat UI.
- `katana-chat-ui-floem` — Floem adapter for the shared KUC chat UI.
- `katana-chat-ui-gpui` — GPUI adapter for the shared KUC chat UI.
- `katana-chat-connectors` — planned ACP connector, direct connector, and
  secret store boundary.

ACP v1 compatibility status and remaining acceptance checks are
documented in [docs/acp-compatibility.md](docs/acp-compatibility.md).

## Manual Host Checks

- `just harness-up` — starts the Floem host adapter for human UI/UX checks.
- `just harness-up egui` — starts the egui host adapter.
- `just harness-up gpui` — starts the GPUI host adapter.

## Storybook

`just storybook` starts the release-build, provider-free Storybook. It uses the same public-KUC runtime as the product UI and provides deterministic Codex, Claude Code, Copilot, and KatanAgent fixtures for input, send, history, vendor selection, model selection, Markdown, and scroll review. It never starts an LLM provider or needs a paid account.

`just storybook-check` verifies the entrypoint and fixture controller contracts without opening a native window. `just storybook-window-smoke` and the full `just check` render the real Storybook in an isolated Linux/Xvfb display, leaving the desktop available for other work. Storybook supports UI exploration and visual review; automated contracts and the required test gates verify correctness. User-performed manual acceptance is waived for the unused initial release. Agent verification of real Japanese IME input continues in private Linux displays and dedicated GitHub macOS runners; current results and unresolved cases are recorded in the [requirements audit](docs/release-requirements-audit.md).

Manual LLM checks use local Ollama. Automated checks do not call paid LLM APIs.

## Linux IME

The GPUI duplicate preedit issue was verified on the 0.3.0 release and
[closed](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/7).
On Linux/X11, the egui and Floem candidate windows can still cover text being
composed ([#11](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/11)).
This display issue is tracked separately. Acceptance still requires a single
commit, no accidental submission, correct cancellation and draft preservation,
and checks of the published apps and interactive Storybook.

## Non-Scope

- Host workspace shell, document state, lint integration, and output execution.
  Hosts normally mount the standard UI crate. API-only custom rendering is
  available for advanced customization, but it is not the default integration
  path.
- Diagram rendering — see
  [`katana-diagram-renderer`](https://github.com/HiroyukiFuruno/katana-diagram-renderer).
- Document export — see
  [`katana-canvas-forge`](https://github.com/HiroyukiFuruno/katana-canvas-forge).

## License

MIT — see [LICENSE](LICENSE).
