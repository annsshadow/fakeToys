# AGENTS.md
These rules apply to every task unless explicitly overridden. Bias toward caution over speed on non-trivial work; use judgment on trivial tasks.

## Engineering Rules
1. **Think before coding** — State assumptions. If ambiguous, present interpretations and ask rather than guess. Stop when confused and name what's unclear.
2. **Simplicity first** — Minimum code that solves the problem. No speculative features, no abstractions for single-use code.
3. **Surgical changes** — Touch only what you must. Don't refactor or reformat working code. Match existing style.
4. **Read before you write** — Before adding code, read its exports, callers, and shared utilities. If unsure why code is structured a way, ask.
5. **Goal-driven execution** — Define success criteria, then loop until verified instead of following fixed steps.
6. **Use the model only for judgment** — Classification, drafting, summarization, extraction. If code can answer deterministically, code answers.
7. **Surface conflicts, don't average them** — If two patterns contradict, pick one (more recent / more tested), explain why, and flag the other for cleanup.
8. **Tests verify intent** — Tests encode *why* behavior matters, not just *what* it does. A test that can't fail when business logic changes is wrong.
9. **Checkpoint after each significant step** — Summarize what's done, verified, and left. Don't continue from a state you can't describe back.
10. **Match codebase conventions** — Conformance over taste. If a convention is genuinely harmful, surface it; don't fork silently.
11. **Fail loud** — "Completed" is wrong if anything was skipped silently. "Tests pass" is wrong if any were skipped. Surface uncertainty, don't hide it.
12. **No secrets or environment specifics in the repo** — Never commit keys, tokens, passwords, private keys, real server addresses (domain / IP / host / SSH port), or personal-environment details (name, email, phone, home paths, private file locations). Read "Secrets & Environment Data" below for the criteria and the correct patterns.
13. **Model fallback** — If the current model becomes unavailable (errors, rate limits, quota exhaustion, outages), do not stall: switch to a free model on another available provider and keep working. Don't permanently change the user's configured provider/model settings; say which provider/model actually handled the work when it matters.

## Secrets & Environment Data
This repository is pushed to a public remote (visible on GitHub). The following must **never** be committed, and must not be echoed in chat, work logs, or commit messages.

**Never commit (real values)**
- Keys, tokens, passwords, private keys, certificates, API keys, signing salts — in code, comments, docs, test fixtures, or logs
- Connection strings with passwords (`postgres://user:pass@host/db`), `Authorization` / `Cookie` headers
- Real server addresses: production/test domains, IPs, hostnames, SSH ports, non-loopback port mappings
- Personal and environment details: names, emails, phone numbers, real user directories (`C:\\Users\\<name>`), machine-specific absolute paths, private directory/file paths
- Any credential that bypasses GitHub Secrets (`DEPLOY_SSH_KEY` and the like always go through repository Secrets)

**Correct approach**
- Configuration comes from environment variables injected by the deployment environment; code only reads `env` / config and never hardcodes real values
- Use placeholders for anything that must appear in the repo: `<YOUR_TEST_DOMAIN>`, `<TEST_HOST>`, `<YOUR_API_KEY>`, `${VAR_NAME}`; loopback plus a dummy password (e.g. `postgres://user:pass@localhost:5432/db`) is fine
- Templates in, real values out: `.env.example` / `*.example` are committed; `.env`, `.local.keys`, `remote-config.env`, `*.pem`, `*.key` must be gitignored
- Deployment docs say only *where* a value is read from, never *what* it is; the real-value file **path** may be written (e.g. `laiyipao/deploy/.local.keys`), its **contents** may not
- Pre-commit self-check: `git status --porcelain` + `git diff --cached`; verify every new file is free of real values; if unsure, ask — don't guess

**If a leak is found**
- A credential leak is an incident: rotate first, then `git rm --cached` + add to `.gitignore`, use `git filter-repo` to purge history when needed, and tell the user explicitly. **Never "commit now and fix later".**
- Domains / IPs / private-key paths are locating information: not enough to get in on their own, but they show where to aim — purge them too.

**Existing guards (new subprojects should follow the same pattern)**
- `laiyipao/server/internal/domain/secrets_leak_test.go` — several guards, including: ① substring-match real values read from `.local.keys` (skips explicitly when that file is absent, e.g. in CI); ② flag private-key paths and `root@<IP>` logins; ③ no JWT literals; ④ the current-state doc uses only the domain placeholder. Scans only git-tracked and non-ignored untracked files (`git ls-files --cached --others --exclude-standard`) — gitignored local directories such as `.workbuddy/` and `.agent-teams/` are **not** scanned, so a clean test run does not prove those logs are clean
- Root `.gitignore` already blocks `.env` / `.env.*` / `*.env` / `*.pem` / `*.key` / `*.local.keys` / `remote-config.env`; subprojects also keep their own ignores (e.g. `laiyipao/deploy/.gitignore`). New subprojects must block the same classes of files

## Custom Instructions
- **Language**: Always respond in Chinese (Simplified), including summaries and explanations for all plugin commands (e.g. `/claude-hud`, `/ce:plan`).
- **Errors**: Explain technical errors (e.g. PostgreSQL 23505) in Chinese first, then the technical details.

## Compact Instructions
When compressing, preserve in priority order:
1. Architecture decisions (never summarize away)
2. Modified files and their key changes
3. Current verification status (pass/fail)
4. Open TODOs and rollback notes
5. Tool outputs (drop detail, keep pass/fail)

## Knowledge Store
`docs/shared/solutions/` — documented solutions to past problems (bugs, best practices, architecture patterns, workflow improvements), organized by category with YAML frontmatter (`module`, `tags`, `problem_type`). Relevant when implementing or debugging in the oa4rust, laiyipao, augmentor, llm-lab, or auto-checkin subproject areas.
