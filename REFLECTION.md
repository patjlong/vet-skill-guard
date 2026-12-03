# Reflection

## Why I built it

I install community skills, plugins, and MCP servers, sometimes through a finder tool that runs `npx skills add -y` on its own. Because extensions run with my privileges, they could hijack an agent or read local files. Written rules are easy for an agent to skip, so on 2 July 2026 I added a `/vet-skill` review alongside a PowerShell PreToolUse hook that triggers on the shell tool call.

That PowerShell guard launched `powershell.exe` on every Bash and PowerShell call, costing roughly 320 to 350 ms each time. Porting it to Rust cut median runtime to 8.7 ms. The Rust binary has been my wired-in Claude Code hook since 12 October 2026, with the PowerShell script kept as rollback. I still rely on it on Windows, though a 17 November 2026 audit flagged that my live hook setup was Windows-only and the Mac mini copy had gone stale.

## What went wrong and what I did

The first patterns ported from PowerShell had fallen behind CLI updates. They looked for `claude marketplace add` and missed `claude plugin marketplace add`, the `claude mcp add` commands, `skills@latest add`, and `claude plugin i`. On 12 October 2026, with my approval, both guards gained those shapes alongside a regression test (`the_gaps_are_closed`) covering those misses and safe commands like `claude plugin init` and `claude mcp list`.

Differential testing uncovered an encoding divergence. A 67-input Node harness (`guard-diff.js`) sends identical bytes to both guards and compares exit code, decision, and reason text. After adding the missing CLI patterns, parity jumped from 47 of 49 to 65 of 67. The two differences were commands joined by a no-break space (`U+00A0`) or an ideographic space (`U+3000`): Rust read UTF-8 and blocked them, while PowerShell read the default console encoding and let them pass (decoding stdin as UTF-8 in PowerShell blocks both).

Independent review also corrected my own export. The first portfolio copy claimed installs waited for a recorded review and called `# vet-ok:<name>` an auditable token. Gemini prepared the copy, and Codex's review rewrote the docs to state the truth: the hook only checks shell text, and any agent can type `vet-ok:` on the honor system.

## How I keep AI-written code honest

Claude Code wrote the October Rust port and the 67-input harness, and Codex helped on implementation and tests. In November, `gpt-6.2-sol` added Antigravity support (`toolCall.args.CommandLine`, allow/deny JSON, `agy` and `gemini` patterns). Gemini prepared this export, Codex reviewed it, and Claude Code leak-screened it. The binary touches neither network nor disk, passes 7 Rust unit tests with 0 failures, and intentionally fails open on empty, malformed, or panicked inputs (11 malformed cases in the harness) so a hook bug never blocks normal shell work.

Since I study business information systems rather than computer science and am not a deeply technical developer, I work by reading the Rust logic, checking JSON input schemas, and diagramming hook decisions in UML, leaving the line-by-line writing and review to AI tools.

## What I'd do differently

The November audit left three gaps open: the honor-system marker, the stale Mac mini copy, and no install gate for Codex or Hermes. Next time I would pair shell reminders with signed review proof across every host.

## Skills applied

- **Rust systems programming.** I used `serde_json` to parse input, `regex` to identify common install commands, and `std::panic::catch_unwind` to handle unwinding panics.
- **Agent hook integration.** I handled Claude Code's `tool_input.command` and Antigravity's `toolCall.args.CommandLine` in one binary, with a separate reply format for each.
- **Differential testing.** I used Node.js `child_process.spawnSync` to send the same 67 inputs to both guards and compare exit codes, decisions, and parsed reason text.
- **Security policy engineering.** I turned a standing extension review rule into a PreToolUse prompt with an honor-system review marker.
