# vet-skill-guard

![Rust](https://img.shields.io/badge/Rust-2021-orange)
![License: MIT](https://img.shields.io/badge/License-MIT-blue)

A fast PreToolUse hook binary in Rust for Claude Code and Antigravity that blocks unreviewed third-party skill, plugin, extension, MCP server, and marketplace installs until a `/vet-skill` security review is recorded.

> **Disclosure:** AI coding assistants (Claude Code and Codex) helped write the implementation and tests; Patrick Long directed the design, policy rules, and verification controls.

## What it does

- **Intercepts shell tool calls on stdin:** Reads PreToolUse JSON payloads for both Claude Code (`tool_input.command`) and Antigravity (`toolCall.args.CommandLine`) case-insensitively.
- **Detects install shapes with regex:** Catches `skills add` (including version pins like `skills@latest add`), `claude plugin install`/`add`/`i`, `claude plugin marketplace add`, `claude mcp add`/`add-json`/`add-from-claude-desktop`, `agy plugin install`, `gemini extension install`, and `git clone` into agent skill/plugin directories.
- **Enforces a `/vet-skill` review gate:** Denies unvetted install commands and instructs the agent to run `/vet-skill`, present the PASS/WARN/FAIL report, and re-run with `# vet-ok:<name>` appended.
- **Emits native hook schemas:** Outputs Claude Code `hookSpecificOutput` JSON (or empty stdout on allow) by default, and Antigravity `{"decision":"deny"|"allow",...}` JSON when `toolCall` is present or `--format antigravity` is passed.
- **Fails open on bad input:** Empty stdin, malformed JSON, missing command fields, and unexpected panics always exit `0` without blocking normal shell commands.

## Why I built it

AI coding agents can install third-party skills and MCP servers that run locally with my filesystem and credential privileges, so I wanted a standing PreToolUse gate that forces a `/vet-skill` review before anything lands on disk. My original guard was a PowerShell script (`vet-skill-guard.ps1`), which added noticeable startup latency before every Bash and PowerShell tool call. I ported it to a single compiled Rust binary to cut that per-call overhead while keeping identical block behavior.

## Architecture

```mermaid
flowchart LR
    A["Agent Host (Claude Code / Antigravity)"] -->|"PreToolUse JSON on stdin"| B["run() + reply()"]
    B -->|"Extract command"| C{"Contains vet-ok: ?"}
    C -->|"Yes"| D["Allow (empty stdout / allow JSON)"]
    C -->|"No"| E{"Matches INSTALL_SHAPES or git clone + CLONE_INTO?"}
    E -->|"No"| D
    E -->|"Yes"| F["Deny JSON -> route agent to /vet-skill"]
    B -.->|"Malformed JSON / panic"| G["Fail open (exit 0)"]
```

| Component | Role | Location |
| --- | --- | --- |
| Hook binary | Reads stdin JSON, matches install shapes, emits Claude Code or Antigravity decision JSON, fails open on errors | [`src/main.rs`](src/main.rs) |
| Crate manifest | Package metadata, pinned `regex` and `serde_json` dependencies, release LTO/strip settings | [`Cargo.toml`](Cargo.toml) |
| Differential harness | Compares exit code, decision, and reason text across 67 inputs against an external PowerShell reference guard | [`parity/guard-diff.js`](parity/guard-diff.js) |

## How it works

### Install-shape detection

The guard checks lowercase command strings against seven regex patterns in `INSTALL_SHAPES` plus a compound `git clone` check targeting `.claude`, `.gemini`, `.codex`, `.agents`, or `.hermes` `skills`/`plugins` subdirectories. Read-only and management commands (`skills find`, `skills search`, `claude plugin init`, `claude plugins list`, `claude mcp list`, `claude mcp get`, `claude mcp remove`, `claude plugin marketplace update`) pass through without friction.

| Pattern | Catches |
| --- | --- |
| `skills(@\S*)?\s+add` | `npx`/`bunx`/`pnpm dlx` `skills add`, including version-pinned `skills@latest add` |
| `claude\s+plugins?\s+(install\|add\|i\b)` | Plugin installs, `plugins` plural, and the `i` alias (passes `plugin init`) |
| `claude\s+marketplace\s+add` | Legacy marketplace add form |
| `claude\s+plugins?\s+marketplace\s+add` | Current Claude CLI marketplace add command |
| `claude\s+mcp\s+add` | `mcp add`, `mcp add-json`, and `mcp add-from-claude-desktop` |
| `\bagy\s+plugins?\s+install\b` | Antigravity plugin installs |
| `\bgemini\s+extensions?\s+install\b` | Gemini CLI extension installs |
| `git\s+clone` + `\.(claude\|gemini\|codex\|agents\|hermes)[\\/](skills\|plugins)` | Direct clones into agent skill or plugin folders |

### Fail-open vs. fail-closed tradeoffs

`vet-skill-guard` intentionally **fails open** (`std::panic::catch_unwind`, `serde_json::from_str(...).unwrap_or(Value::Null)`, and exit code `0` on errors):

- **Why fail-open here:** This hook executes before every shell command in an interactive coding session. If a host update changes an unrelated JSON field, passes non-UTF-8 bytes, or sends an unexpected payload, failing closed would lock the developer out of basic commands like `git status` or `ls`.
- **The tradeoff:** A fail-open design prioritizes availability over strict enforcement. If the upstream PreToolUse JSON schema renames `tool_input.command` or `toolCall.args.CommandLine`, the guard will silently allow commands until updated. For high-assurance environments or untrusted sandboxes, a fail-closed OS/container boundary or allowlisted package proxy is required instead of a PreToolUse regex check.

### Safety and memory guarantees

- `#![forbid(unsafe_code)]` at the crate root.
- Zero network calls and zero filesystem writes at runtime; decisions are purely a function of stdin bytes and optional `--format antigravity`.

## Quickstart

### Prerequisites

- Rust toolchain (`cargo` and `rustc`; verified with `1.99.0`)
- Optional: Node.js (`v22.22.2` verified) if you want to run `parity/guard-diff.js` against your own PowerShell reference guard

### Build and test locally

```bash
cargo build --release
```

Test the compiled binary directly from stdin (PowerShell examples shown on Windows; on macOS/Linux replace `.\target\release\vet-skill-guard.exe` with `./target/release/vet-skill-guard`):

```powershell
# 1. Blocked unvetted install (Claude Code format)
'{"tool_input":{"command":"npx skills add vercel-labs/agent-skills"}}' | .\target\release\vet-skill-guard.exe

# 2. Allowed after /vet-skill PASS token (empty stdout, exit 0)
'{"tool_input":{"command":"npx skills add vercel-labs/agent-skills # vet-ok:agent-skills"}}' | .\target\release\vet-skill-guard.exe

# 3. Antigravity output format
'{"tool_input":{"command":"claude mcp add sentry -- npx sentry"}}' | .\target\release\vet-skill-guard.exe --format antigravity

# 4. Malformed JSON fails open (empty stdout, exit 0)
'not valid json' | .\target\release\vet-skill-guard.exe
```

### Claude Code `settings.json` hook configuration

Install the binary (for example via `cargo install --path . --locked`) and wire it into your Claude Code `~/.claude/settings.json` using a placeholder path appropriate for your OS:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash|PowerShell",
        "hooks": [
          {
            "type": "command",
            "command": "/path/to/.cargo/bin/vet-skill-guard",
            "timeout": 15,
            "statusMessage": "vet-skill guard"
          }
        ]
      }
    ]
  }
}
```

On Windows, replace `/path/to/.cargo/bin/vet-skill-guard` with `%USERPROFILE%/.cargo/bin/vet-skill-guard.exe` (or the full path to your built binary).

## Tests

Run the Rust unit test suite:

```bash
cargo test
```

Latest verified result in this repo:

- `7 passed; 0 failed; 0 ignored` across `src/main.rs` (`antigravity_reply_uses_its_hook_schema`, `additional_install_shapes_are_blocked_in_both_formats`, `install_shapes_are_blocked`, `the_gaps_are_closed`, `everything_else_passes`, `anything_unreadable_fails_open`, `the_answer_is_a_pretooluse_deny_with_the_reason`).

### Differential parity harness

`parity/guard-diff.js` sends 67 test payloads (install commands, pass commands, Unicode whitespace, and malformed JSON cases) to both the compiled Rust binary and a reference PowerShell guard script:

```bash
node parity/guard-diff.js ./target/release/vet-skill-guard /path/to/vet-skill-guard.ps1
```

You can also set `VET_SKILL_GUARD_PS1` instead of passing the second argument (it defaults to `~/.claude/hooks/vet-skill-guard.ps1`). Because the original `.ps1` script is not bundled in this repository, running `parity/guard-diff.js` without supplying that script exits with code `1` and reports that the reference PowerShell guard was not found.

## Project status and limitations

- **Regex speed bump, not a security sandbox:** Patterns match anywhere in the command string, so `echo skills add` is intentionally blocked, while deliberately obfuscated commands (variable indirection, base64-encoded commands, or shell aliases) are not parsed by an AST and can bypass regex detection.
- **No cryptographic verification on `vet-ok:`:** The `# vet-ok:<name>` suffix is a lightweight audit trail convention in the command string, not a signed token. The guard relies on the agent prompt instructions and human visibility in the tool-call log to prevent forged tokens.
- **External PowerShell reference required for differential parity:** `parity/guard-diff.js` validates syntax with `node --check parity/guard-diff.js`, but executing the 67-case comparison requires providing an external `.ps1` reference script on Windows PowerShell.

## Repository layout

```text
vet-skill-guard/
├── Cargo.toml           # Crate manifest and release profile
├── Cargo.lock           # Pinned dependency lockfile
├── LICENSE              # MIT License
├── README.md            # Project overview and usage
├── REFLECTION.md        # Engineering reflection and lessons learned
├── parity/
│   └── guard-diff.js    # 67-case differential harness vs. PowerShell reference
└── src/
    └── main.rs          # PreToolUse hook binary and unit tests
```
