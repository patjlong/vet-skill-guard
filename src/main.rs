//! vet-skill-guard: Pat's PreToolUse guard for Claude Code and Antigravity, in Rust.
//!
//! The Claude rules come from `~/.claude/hooks/vet-skill-guard.ps1`. The Rust guard also
//! blocks installing a third-party skill, plugin, MCP server or marketplace until it has been
//! security-reviewed with the /vet-skill skill (Pat's global policy in ~/.claude/CLAUDE.md).
//!
//! Contract:
//! - reads the PreToolUse event JSON from stdin (Bash and PowerShell tool calls);
//! - a command in an INSTALL shape that does not carry a `vet-ok:` token gets a PreToolUse
//!   "deny" decision that routes the agent to /vet-skill;
//! - other calls pass with no output for Claude Code, or an "allow" decision for Antigravity;
//! - it FAILS OPEN on any error (bad JSON, no command, even a panic), so it can never brick a
//!   normal shell command. The exit code is always 0.
//!
//! Why Rust: the PowerShell guard started powershell.exe before every Bash and PowerShell call,
//! about 320 ms each time. This makes the same decision in a few milliseconds.

#![forbid(unsafe_code)]

use std::io::{self, Read, Write};

use regex::Regex;
use serde_json::{json, Value};

/// The install shapes. Only installs are gated: discovery (`skills find`, `skills search`) and
/// listing land no code on disk and pass through. The first PowerShell patterns missed the CLI's
/// real marketplace command, MCP servers, version-pinned `skills@latest add`, `plugin i` and
/// `plugins install`; those were added on 2026-10-12, in both guards.
const INSTALL_SHAPES: [&str; 7] = [
    r"skills(@\S*)?\s+add",                   // npx/bunx/pnpm dlx skills add ..., also skills@latest add
    r"claude\s+plugins?\s+(install|add|i\b)", // `i` is install's alias; `plugins` the command's
    r"claude\s+marketplace\s+add",
    r"claude\s+plugins?\s+marketplace\s+add", // the CLI's real marketplace command
    r"claude\s+mcp\s+add",                    // MCP servers: add, add-json, add-from-claude-desktop
    r"\bagy\s+plugins?\s+install\b",
    r"\bgemini\s+extensions?\s+install\b",
];
/// A clone is an install when it lands in a skills or plugins folder.
const CLONE: &str = r"git\s+clone";
const CLONE_INTO: &str = r"\.(claude|gemini|codex|agents|hermes)[\\/](skills|plugins)";
/// Review already happened this turn: the /vet-skill skill appends "# vet-ok:<name>".
const VETTED: &str = "vet-ok:";

const REASON: &str = "BLOCKED by the vet-skill guard.

This command installs a third-party Claude skill / plugin / MCP server. Those run with Pat's privileges and can read his files, so per Pat's standing policy they must be security-reviewed BEFORE they land on disk.

Do this now:
  1. Run the /vet-skill skill on the install target in this command.
  2. Show Pat the PASS / WARN / FAIL report.
  3. ONLY if the verdict is PASS (and Pat accepts any WARN items), re-run the EXACT install command with an appended token:  # vet-ok:<skill-name>

Do not add the vet-ok token without actually running /vet-skill and getting a PASS. The token is the on-record proof that the review happened.";

/// PowerShell's `-match`: case-insensitive, anywhere in the text.
fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(&format!("(?i){pattern}")).is_ok_and(|re| re.is_match(text))
}

fn unvetted_install(command: &str) -> bool {
    let c = command.to_lowercase();
    if c.contains(VETTED) {
        return false;
    }
    INSTALL_SHAPES.iter().any(|shape| matches(shape, &c))
        || (matches(CLONE, &c) && matches(CLONE_INTO, &c))
}

fn reply(input: &str, force_antigravity: bool) -> Option<String> {
    let event: Value = serde_json::from_str(input).unwrap_or(Value::Null);
    let tool_call = event.get("toolCall");
    let command = match tool_call {
        Some(call) => call["args"]["CommandLine"].as_str(),
        None => event["tool_input"]["command"].as_str(),
    };
    let blocked = command.is_some_and(unvetted_install);
    if force_antigravity || tool_call.is_some() {
        let decision = if blocked {
            let reason = REASON.replace(
                "Claude skill / plugin / MCP server",
                "skill / plugin / extension / MCP server / marketplace",
            );
            json!({"decision": "deny", "reason": reason})
        } else {
            json!({"decision": "allow"})
        };
        return Some(decision.to_string());
    }
    blocked.then(|| deny(REASON))
}

/// The PreToolUse answer that stops the call and tells Claude why.
pub fn deny(reason: &str) -> String {
    json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }
    })
    .to_string()
}

fn run() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let force_antigravity = args.windows(2).any(|pair| pair[0] == "--format" && pair[1] == "antigravity");
    let mut raw = Vec::new();
    if io::stdin().read_to_end(&mut raw).is_err() {
        raw.clear();
    }
    if let Some(answer) = reply(&String::from_utf8_lossy(&raw), force_antigravity) {
        let mut out = io::stdout().lock();
        let _ = out.write_all(answer.as_bytes());
        let _ = out.flush();
    }
}

fn main() {
    // Fail open, silently: a security speed bump must never break normal commands.
    std::panic::set_hook(Box::new(|_| {}));
    let _ = std::panic::catch_unwind(run);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(command: &str) -> String {
        json!({"session_id": "s", "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": command}}).to_string()
    }

    fn blocks(command: &str) -> bool {
        reply(&event(command), false).is_some()
    }

    fn agy_event(command: &str) -> String {
        json!({"toolCall": {"name": "run_command", "args": {"CommandLine": command}}}).to_string()
    }

    #[test]
    fn antigravity_reply_uses_its_hook_schema() {
        let allowed = reply(&agy_event("git status"), false).unwrap();
        assert_eq!(allowed, r#"{"decision":"allow"}"#);
        let denied = reply(&agy_event("npx skills add foo"), false).unwrap();
        let denied: Value = serde_json::from_str(&denied).unwrap();
        assert_eq!(denied["decision"], "deny");
        assert!(denied["reason"].as_str().unwrap().contains("/vet-skill"));
        assert!(denied.get("hookSpecificOutput").is_none());
        assert_eq!(reply("{", true).as_deref(), Some(r#"{"decision":"allow"}"#));
        assert_eq!(reply(&event("npx skills add foo"), true), Some(denied.to_string()));
        assert_eq!(
            reply(&agy_event("agy plugins install foo # vet-ok:foo"), false).as_deref(),
            Some(r#"{"decision":"allow"}"#)
        );
    }

    #[test]
    fn additional_install_shapes_are_blocked_in_both_formats() {
        for command in [
            "agy plugins install foo",
            "AGY plugin\tinstall foo",
            "gemini extensions install foo",
            "gemini extension install foo",
            "git clone x ~/.gemini/skills/x",
            r"git clone x C:\Users\user\.codex\plugins\x",
            "git clone x .agents/skills/x",
            r"git clone x .hermes\plugins\x",
        ] {
            assert!(blocks(command), "{command:?} should be blocked");
            let result: Value = serde_json::from_str(&reply(&agy_event(command), false).unwrap()).unwrap();
            assert_eq!(result["decision"], "deny", "{command:?}");
        }
        for command in [
            "agy plugins list",
            "gemini extensions list",
            "git clone x ~/.codex/examples/x",
            "gemini extensions install foo # vet-ok:foo",
        ] {
            assert!(!blocks(command), "{command:?} should pass");
        }
    }

    #[test]
    fn install_shapes_are_blocked() {
        for command in [
            "npx skills add vercel-labs/agent-skills",
            "bunx skills add foo",
            "pnpm dlx skills   add foo",
            "NPX SKILLS ADD foo",
            "npx skills\tadd foo",
            "npx skills\u{a0}add foo",
            "claude plugin install foo@bar",
            "claude plugin add foo",
            "claude  Plugin\ninstall foo",
            "claude marketplace add owner/repo",
            "git clone https://github.com/x/y ~/.claude/skills/y",
            r"git clone https://github.com/x/y C:\Users\user\.claude\plugins\y",
            "cd /tmp && git   clone x && cp -r x .claude/skills/",
            "echo skills add",
        ] {
            assert!(blocks(command), "{command:?} should be blocked");
        }
    }

    /// The shapes the first patterns missed, closed on 2026-10-12.
    #[test]
    fn the_gaps_are_closed() {
        for command in [
            "claude plugin marketplace add owner/repo",
            "claude plugins marketplace add owner/repo",
            "claude mcp add my-server -- npx my-mcp-server",
            "claude mcp add --transport http sentry https://mcp.sentry.dev/mcp",
            r#"claude mcp add-json foo '{"type":"stdio","command":"npx"}'"#,
            "claude mcp add-from-claude-desktop",
            "CLAUDE MCP ADD x -- y",
            "npx -y skills@latest add anthropics/skills --skill pdf",
            "pnpm dlx skills@1.2.3 add foo",
            "claude plugin i foo@bar",
            "claude plugins install foo@bar",
            "claude plugins i foo",
        ] {
            assert!(blocks(command), "{command:?} should be blocked");
        }
        for command in [
            "claude plugin init my-plugin",
            "claude plugins list",
            "claude plugin marketplace remove foo",
            "claude plugin marketplace update",
            "claude mcp list",
            "claude mcp get foo",
            "claude mcp remove foo",
            "npx skills@latest find pdf",
            "claude mcp add foo -- x # vet-ok:foo",
        ] {
            assert!(!blocks(command), "{command:?} should pass");
        }
    }

    #[test]
    fn everything_else_passes() {
        for command in [
            "git status",
            "ls -la ~/.claude/skills",
            "npx skills find pdf",
            "npx skills search pdf",
            "claude plugin list",
            "claude plugin marketplace list",
            "git clone https://github.com/x/y ~/dev/y",
            "skillsadd",
            "claude pluginsinstall",
            // A review on record lets the exact install through.
            "npx skills add foo # vet-ok:foo",
            "claude plugin install foo # VET-OK:foo",
        ] {
            assert!(!blocks(command), "{command:?} should pass");
        }
    }

    #[test]
    fn anything_unreadable_fails_open() {
        for input in ["", "   \n", "not json", "{", "[]", "null", r#"{"tool_input": {}}"#, r#"{"tool_input": {"command": null}}"#, r#"{"tool_input": {"command": 42}}"#, r#"{"tool_input": {"command": "   "}}"#, r#"{"command": "npx skills add foo"}"#] {
            assert!(reply(input, false).is_none(), "{input:?} should fail open");
        }
    }

    #[test]
    fn the_answer_is_a_pretooluse_deny_with_the_reason() {
        let out: Value = serde_json::from_str(&deny(REASON)).unwrap();
        assert_eq!(out["hookSpecificOutput"]["hookEventName"], "PreToolUse");
        assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
        assert!(out["hookSpecificOutput"]["permissionDecisionReason"].as_str().unwrap().starts_with("BLOCKED by the vet-skill guard."));
        assert!(!deny(REASON).ends_with('\n'));
    }
}
