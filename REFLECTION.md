# Reflection

## Skills applied

- **Rust systems programming (`#![forbid(unsafe_code)]`, `serde_json`, `regex`)**: Built a small, dependency-light CLI binary with `std::panic::catch_unwind` and `from_utf8_lossy` so hook execution stays fast and cannot crash a coding session.
- **Agent hook integration (Claude Code and Antigravity)**: Implemented dual-schema JSON parsing (`tool_input.command` and `toolCall.args.CommandLine`) and dual output serialization (`hookSpecificOutput` vs. `{decision, reason}`) in one binary.
- **Differential testing (Node.js `child_process.spawnSync`)**: Used a 67-case differential harness (`parity/guard-diff.js`) to compare exit codes, decisions, and exact block messages byte-for-byte against the original PowerShell guard.
- **Security policy engineering**: Translated an operational standing rule ("no unreviewed third-party skill/plugin/MCP installs") into an automated PreToolUse gate with an auditable bypass token (`# vet-ok:<name>`).

## What I learned

- **Regex rules drift behind CLI changes**: My first set of patterns missed `claude plugin marketplace add`, `claude mcp add` (and its `add-json` / `add-from-claude-desktop` variants), version-pinned `skills@latest add`, and `claude plugin i` aliases. Auditing real CLI commands and adding `the_gaps_are_closed` regression test suite taught me to test both missed install shapes and near-miss read-only commands (`mcp list`, `plugin init`, `marketplace update`).
- **Character encoding differences break naive parity**: Comparing PowerShell and Rust on identical UTF-8 bytes surfaced two edge cases involving Unicode whitespace (`U+00A0` no-break space and `U+3000` ideographic space). PowerShell read stdin through the Windows console code page and garbled those characters, while Rust decoded UTF-8 cleanly and matched `\s+`. Neither string executes an install in a real shell, so the discrepancy was harmless, but differential testing caught a subtle platform behavior I would not have guessed by reading the regex alone.
- **Hook latency matters when a check runs on every command**: Spawning `powershell.exe` before every Bash or PowerShell tool call created noticeable per-turn drag (~320-350 ms overhead per call). Replacing the runtime interpreter with a compiled Rust binary removes that startup penalty and makes always-on guardrails practical.
- **Fail-open is a deliberate UX tradeoff, not a free lunch**: Setting a silent panic hook and returning exit code 0 on malformed JSON ensures a buggy or unexpected hook payload never locks me out of my own terminal, at the cost of not enforcing the check if the upstream hook schema changes unexpectedly.

## Real-world use and career relevance

As engineering teams adopt coding agents and MCP integrations, one of the highest-risk supply-chain moments is an agent installing a third-party skill, extension, or MCP server with the developer's local filesystem and credential privileges. A lightweight PreToolUse hook sits right at the tool-execution boundary, enforcing a human-in-the-loop review gate without requiring network calls or heavy sandboxing for everyday work.

Designing, porting, and differential-testing this guard maps directly to AI governance, secure agent deployment, and compliance automation work: defining clear control boundaries, documenting why a control fails open vs. closed, maintaining regression suites when tool interfaces evolve, and validating behavior across implementations before cutting over in production.
