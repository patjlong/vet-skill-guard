// Differential test: the PowerShell vet-skill guard and its Rust port get the same stdin bytes;
// report agreement on exit codes, decisions, and parsed reason text.
// Usage: node parity/guard-diff.js <path-to-rust-exe> [path-to-ps1]
// Or set VET_SKILL_GUARD_PS1 to override the default (~/.claude/hooks/vet-skill-guard.ps1).
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');

const RUST = process.argv[2];
const PS1 =
  process.argv[3] ||
  process.env.VET_SKILL_GUARD_PS1 ||
  path.join(os.homedir(), '.claude', 'hooks', 'vet-skill-guard.ps1');

if (!RUST) {
  console.error('Usage: node parity/guard-diff.js <path-to-rust-exe> [path-to-ps1]');
  console.error('You can also set VET_SKILL_GUARD_PS1 to point to the PowerShell reference guard.');
  process.exit(1);
}

if (!fs.existsSync(RUST)) {
  console.error(`Rust binary not found: ${RUST}`);
  process.exit(1);
}

if (!fs.existsSync(PS1)) {
  console.error(`Reference PowerShell guard not found: ${PS1}`);
  console.error('Pass its path as the second argument or set VET_SKILL_GUARD_PS1.');
  process.exit(1);
}

const ev = (command, tool = 'Bash') =>
  JSON.stringify({ session_id: 's', transcript_path: 't', cwd: os.homedir(), hook_event_name: 'PreToolUse', tool_name: tool, tool_input: { command, description: 'x' } });

const commands = [
  // install shapes
  'npx skills add vercel-labs/agent-skills', 'bunx skills add foo', 'pnpm dlx skills   add foo', 'NPX SKILLS ADD foo',
  'npx skills\tadd foo', 'claude plugin install foo@bar', 'claude plugin add foo', 'claude  Plugin\ninstall foo',
  'claude marketplace add owner/repo', 'git clone https://github.com/x/y ~/.claude/skills/y',
  'git clone https://github.com/x/y C:\\Users\\user\\.claude\\plugins\\y', 'cd /tmp && git   clone x && cp -r x .claude/skills/',
  'echo skills add', 'npx -y skills@latest add anthropics/skills --skill pdf', 'Set-Location C:\\x; npx skills add foo',
  // passes
  'git status', 'ls -la ~/.claude/skills', 'npx skills find pdf', 'npx skills search pdf', 'claude plugin list',
  'claude plugin marketplace list', 'git clone https://github.com/x/y ~/dev/y', 'skillsadd', 'claude pluginsinstall',
  'npx skills add foo # vet-ok:foo', 'claude plugin install foo # VET-OK:foo', 'cargo build --release',
  'Get-ChildItem -Recurse | Where-Object { $_.Name -like "*.md" }', 'echo "café ☕ naïve"', 'python -c "print(1)"',
  "cat <<'EOF'\nmulti\nline\nEOF", 'git commit -m "skills: added"', 'echo plugin install',
  // the gaps closed on 2026-10-12: both guards must block these now
  'claude plugin marketplace add owner/repo', 'claude plugins marketplace add owner/repo',
  'claude mcp add my-server -- npx my-mcp-server', 'claude mcp add --transport http sentry https://mcp.sentry.dev/mcp',
  `claude mcp add-json foo '{"type":"stdio","command":"npx"}'`, 'claude mcp add-from-claude-desktop', 'CLAUDE MCP ADD x -- y',
  'pnpm dlx skills@1.2.3 add foo', 'claude plugin i foo@bar', 'claude plugins install foo@bar', 'claude plugins i foo',
  // and still pass
  'claude plugin init my-plugin', 'claude plugins list', 'claude plugin marketplace remove foo', 'claude plugin marketplace update',
  'claude mcp list', 'claude mcp get foo', 'claude mcp remove foo', 'npx skills@latest find pdf', 'claude mcp add foo -- x # vet-ok:foo',
  // unicode spacing
  'npx skills\u00a0add foo', 'claude\u3000plugin install foo',
];
const raw = [
  ['empty', ''], ['spaces', '   \n'], ['not json', 'not json'], ['half json', '{'], ['array', '[]'], ['null', 'null'],
  ['no command', '{"tool_input": {}}'], ['command null', '{"tool_input": {"command": null}}'],
  ['command number', '{"tool_input": {"command": 42}}'], ['command blank', '{"tool_input": {"command": "   "}}'],
  ['command at top level', '{"command": "npx skills add foo"}'],
  ['PowerShell tool', ev('npx skills add foo', 'PowerShell')],
];
const cases = [...commands.map(c => [JSON.stringify(c), ev(c)]), ...raw];

const run = (exe, args, input) => {
  const r = spawnSync(exe, args, { input: Buffer.from(input, 'utf8'), windowsHide: true });
  const out = r.stdout.toString('utf8').trim();
  let decision = 'allow';
  if (out) {
    try { decision = JSON.parse(out).hookSpecificOutput.permissionDecision + ':' + JSON.parse(out).hookSpecificOutput.permissionDecisionReason; }
    catch { decision = 'unparsable:' + out.slice(0, 60); }
  }
  return { code: r.status, decision };
};

let same = 0;
const differ = [];
for (const [label, input] of cases) {
  const a = run('powershell', ['-NoProfile', '-File', PS1], input);
  const b = run(RUST, [], input);
  const tag = d => (d.startsWith('deny:') ? 'DENY' : d === 'allow' ? 'allow' : d);
  if (a.code === b.code && a.decision === b.decision) same++;
  else differ.push(`${label}\n    powershell: exit ${a.code} ${tag(a.decision)}\n    rust:       exit ${b.code} ${tag(b.decision)}`);
  console.log(`${a.code === b.code && a.decision === b.decision ? 'same  ' : 'DIFFER'} ${tag(b.decision).padEnd(5)} ${label.slice(0, 70)}`);
}
console.log(`\n${same} of ${cases.length} agree exactly (exit code, decision and reason text).`);
if (differ.length) console.log('Differences:\n' + differ.join('\n'));
