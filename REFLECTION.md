# Reflection

The README section "How I build with AI" lists which AI tools did which parts of this work under my direction.

## Skills applied

- **Rust systems programming.** I used `serde_json` to parse input, `regex` to identify common install commands, and `std::panic::catch_unwind` to handle unwinding panics.
- **Agent hook integration.** I handled Claude Code's `tool_input.command` and Antigravity's `toolCall.args.CommandLine` in one binary, with a separate reply format for each.
- **Differential testing.** I used Node.js `child_process.spawnSync` to send the same 67 inputs to both guards and compare exit codes, decisions, and parsed reason text.
- **Security policy engineering.** I turned a standing extension review rule into a PreToolUse prompt with an honor-system review marker.

## What I learned

- **Regex rules drift behind CLI changes.** My first set of patterns missed `claude plugin marketplace add`, the `claude mcp add` family, `skills@latest add`, and aliases like `claude plugin i`. I added regression coverage for those misses and for nearby commands such as `claude mcp list` and `claude plugin marketplace update`.
- **Check encoding as well as regexes.** Two Unicode whitespace inputs (`U+00A0` and `U+3000`) produced different decisions. The PowerShell guard allowed both with its default stdin encoding and denied both when stdin was explicitly decoded as UTF-8. Rust denied both.
- **Account for interpreter startup.** The PowerShell hook starts an interpreter for every covered shell call, even when the command passes. A compiled executable removes that startup step.
- **Decide how malformed events should behave.** I chose to let shell calls continue when the guard cannot read a command. That keeps normal work moving, but a host schema change could silently let install attempts through.

## Real-world use and career relevance

Installing third-party extensions can give their code access to a developer's environment. I used a PreToolUse hook to put the review reminder at the point where an agent proposes an install. That experience helps me explain where a control depends on cooperation and what evidence would be needed to prove a review took place.

Designing, porting, and differential-testing this guard maps directly to AI governance, secure agent deployment, and compliance automation work: defining clear control boundaries, documenting why a control fails open vs. closed, maintaining regression suites when tool interfaces evolve, and validating behavior across implementations before cutting over in production.
