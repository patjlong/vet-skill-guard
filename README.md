# vet-skill-guard

![Rust](https://img.shields.io/badge/Rust-2021-orange)
![License: MIT](https://img.shields.io/badge/License-MIT-blue)

A Rust PreToolUse hook for Claude Code and Antigravity that flags common third-party install commands and prompts for a `/vet-skill` review.

## What it does

- **Reads shell tool calls on stdin.** It accepts PreToolUse JSON from Claude Code (`tool_input.command`) and Antigravity (`toolCall.args.CommandLine`).
- **Matches common install commands.** Examples include `skills add`, `claude plugin install`, `claude mcp add`, `agy plugin install`, `gemini extensions install`, and clones that mention agent skills or plugins paths.
- **Prompts for `/vet-skill` review.** It denies matching install commands that lack the marker and asks the agent to present a PASS/WARN/FAIL report.
- **Returns a hook decision.** Claude Code gets `hookSpecificOutput` on deny and empty stdout on allow. Antigravity gets a `decision` of `"allow"` or `"deny"` when `toolCall` is present or `--format antigravity` is passed.
- **Fails open on bad input.** Empty stdin, malformed JSON, missing command fields, and caught panics produce no denial and exit with code `0`.

## Why I built it

I wanted a reminder to review third-party extensions before installing them because local extensions can run with my filesystem and credential access. My original guard started PowerShell for each covered shell tool call. I ported it to Rust to remove that interpreter startup and used differential tests to check which decisions carried over.

## How I build with AI

I don't build with a single coding assistant. I combine and orchestrate Gemini through Antigravity, Grok (the Grok CLI and my Grok Bot), Codex, Claude Code, local Qwen models, and local Inkling 2 Mini models that I run with llama.cpp on my own Mac mini, along with other open source tools. I directed the design and the review policy for this guard and approved each stage of the work.

Two tools worked on this project:

- Claude Code wrote the first Rust port of my PowerShell guard in October 2026, closed the gaps I asked it to fix, and built the 67-input parity harness in `parity/`.
- Codex (gpt-6.2-sol, run as a sub-agent from T3 Code) added Antigravity support in November 2026: the `toolCall.args.CommandLine` input, allow and deny decision output, `--format antigravity`, the `agy` and `gemini` install patterns, the wider clone-path check, new tests, and a README rewrite.

This portfolio copy was prepared by Gemini in Antigravity, independently reviewed by Codex, and orchestrated and leak-screened by Claude Code, with me directing and approving.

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

The guard checks command text case-insensitively against seven regex patterns in `INSTALL_SHAPES`. A separate check looks for both `git clone` and an agent skills or plugins path in the same command text. Standalone commands such as `skills find`, `claude plugin init`, `claude mcp list`, and `claude plugin marketplace update` pass through.

| Pattern | Catches |
| --- | --- |
| `skills(@\S*)?\s+add` | `npx`/`bunx`/`pnpm dlx` `skills add`, including tags like `@latest` and pinned versions |
| `claude\s+plugins?\s+(install\|add\|i\b)` | Plugin installs, `plugins` plural, and the `i` alias (passes `plugin init`) |
| `claude\s+marketplace\s+add` | Legacy marketplace add form |
| `claude\s+plugins?\s+marketplace\s+add` | Current Claude CLI marketplace add command |
| `claude\s+mcp\s+add` | `mcp add`, `mcp add-json`, and `mcp add-from-claude-desktop` |
| `\bagy\s+plugins?\s+install\b` | Antigravity plugin installs |
| `\bgemini\s+extensions?\s+install\b` | Gemini CLI extension installs |
| `git\s+clone` + `\.(claude\|gemini\|codex\|agents\|hermes)[\\/](skills\|plugins)` | Direct clones into agent skill or plugin folders |

### Fail-open vs. fail-closed tradeoffs

`vet-skill-guard` intentionally **fails open** on malformed JSON, missing command fields, and caught panics.

I chose this behavior to keep covered shell tools usable when the host sends an unexpected payload. If a host update renames the command field, the guard will allow those calls through, including install attempts, until the parser is updated.

### Safety and memory guarantees

- `#![forbid(unsafe_code)]` at the crate root.
- The hook reads stdin and writes its reply to stdout. It makes no network calls or filesystem writes at runtime.

## Quickstart

### Prerequisites

- Rust toolchain with `cargo` and `rustc` (verified with `1.99.0`)
- Optional for differential testing: Node.js (`v22.22.2` verified), Windows PowerShell, and an external reference guard script

### Build and test locally

```bash
cargo build --release
```

Test the compiled binary directly from stdin (PowerShell examples shown on Windows; on macOS/Linux replace `.\target\release\vet-skill-guard.exe` with `./target/release/vet-skill-guard`):

```powershell
# 1. Blocked unvetted install (Claude Code format)
'{"tool_input":{"command":"npx skills add vercel-labs/agent-skills"}}' | .\target\release\vet-skill-guard.exe

# 2. Review marker passes (empty stdout, exit 0)
'{"tool_input":{"command":"npx skills add vercel-labs/agent-skills # vet-ok:agent-skills"}}' | .\target\release\vet-skill-guard.exe

# 3. Antigravity output format
'{"tool_input":{"command":"claude mcp add sentry -- npx sentry"}}' | .\target\release\vet-skill-guard.exe --format antigravity

# 4. Malformed JSON fails open (empty stdout, exit 0)
'not valid json' | .\target\release\vet-skill-guard.exe
```

### Claude Code `settings.json` hook configuration

Install the binary with `cargo install --path . --locked`. In your Claude Code `~/.claude/settings.json`, add this hook and replace the placeholder with the full path to the executable. An empty `args` array uses direct execution, including for paths with spaces. See the [Claude Code hook reference](https://code.claude.com/docs/en/hooks#exec-form-and-shell-form).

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
            "args": [],
            "timeout": 15,
            "statusMessage": "vet-skill guard"
          }
        ]
      }
    ]
  }
}
```

On Windows, use the full expanded path ending in `vet-skill-guard.exe`. In a JSON string, use forward slashes or escape each backslash.

## Tests

Run the Rust unit test suite:

```bash
cargo test
```

Latest verified result in this repo:

- `7 passed; 0 failed; 0 ignored` across `src/main.rs` (`antigravity_reply_uses_its_hook_schema`, `additional_install_shapes_are_blocked_in_both_formats`, `install_shapes_are_blocked`, `the_gaps_are_closed`, `everything_else_passes`, `anything_unreadable_fails_open`, `the_answer_is_a_pretooluse_deny_with_the_reason`).

### Differential parity harness

`parity/guard-diff.js` sends 67 test payloads (install commands, pass commands, Unicode whitespace, and malformed JSON cases) to both the compiled Rust binary and a reference PowerShell guard script:

```powershell
node parity/guard-diff.js .\target\release\vet-skill-guard.exe 'C:/path/to/vet-skill-guard.ps1'
```

The second argument overrides `VET_SKILL_GUARD_PS1`, which in turn overrides the default `~/.claude/hooks/vet-skill-guard.ps1` path. The reference script is external. If it cannot be found, the harness reports the missing path and exits with code `1`.

On Windows PowerShell, **65 of 67 cases matched** on exit code, decision, and reason text. The two Unicode-whitespace cases were denied by Rust and allowed by PowerShell with its default stdin encoding. The harness prints differences and its match count to stdout even when it exits with code `0`.

## Project status and limitations

- **Limited to matching shell text.** The hook can flag harmless text such as `echo skills add` and miss installs outside its patterns or covered shell tools. It is a reminder for cooperative agents. A hostile agent can bypass it.
- **Honor-system marker.** Any agent can type `# vet-ok:<name>` and bypass the check without running a review. The hook accepts the case-insensitive `vet-ok:` substring anywhere in the command. It does not validate the name, verdict, or approval.
- **Deliberate fail-open behavior.** Malformed input exits with code `0` and leaves the proposed command subject to the host's normal permissions.

## Repository layout

```text
vet-skill-guard/
├── .gitignore           # Local build output and configuration exclusions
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
