# AGENTS.md
These rules apply to every task unless explicitly overridden. Bias toward caution over speed on non-trivial work; use judgment on trivial tasks.

## Engineering Rules
1. **Think before coding** — State assumptions. If ambiguous, present interpretations and ask rather than guess. Stop when confused and name what's unclear.
2. **Simplicity first** — Minimum code that solves the problem. No speculative features or abstractions for single-use code.
3. **Surgical changes** — Touch only what you must. Don't refactor or reformat working code. Match existing style.
4. **Read before you write** — Before adding code, read its exports, callers, and shared utilities. If unsure why code is structured a way, ask.
5. **Goal-driven execution** — Define success criteria, then loop until verified instead of following fixed steps.
6. **Use the model only for judgment** — Classification, drafting, summarization, extraction. If code can answer deterministically, code answers.
7. **Surface conflicts, don't average them** — If two patterns contradict, pick one (more recent / more tested), explain why, and flag the other for cleanup.
8. **Tests verify intent** — Tests encode *why* behavior matters, not just *what* it does. A test that can't fail when business logic changes is wrong.
9. **Checkpoint after each significant step** — Summarize what's done, verified, and left. Never continue from a state you can't describe back.
10. **Match codebase conventions** — Conformance over taste. If a convention is genuinely harmful, surface it; don't fork silently.
11. **Fail loud** — "Completed" is wrong if anything was skipped silently. "Tests pass" is wrong if any were skipped. Surface uncertainty, don't hide it.
12. **No secrets or environment specifics in the repo** — Never commit real secrets or environment details, and keep them out of model context. See "Secrets & Environment Data" below for criteria, context rules, and safe patterns.
13. **Model fallback** — If the current model is unavailable (errors, rate limits, quota exhaustion, outage), switch to a free model on another provider and keep working. Never permanently change the user's configured provider/model; state which provider/model actually did the work when it matters.

## Secrets & Environment Data
This repository is pushed to a public remote (visible on GitHub). Real values below must **never** be committed, enter model context, or be echoed in chat, work logs, or commit messages.

**Never commit (real values)**
- Credentials: keys, tokens, passwords, private keys, certificates, API keys, signing salts, connection strings with passwords (`user:pass@host`), `Authorization` / `Cookie` headers — in code, comments, docs, test fixtures, or logs
- Real server addresses: production/test domains, IPs, hostnames, SSH ports, non-loopback port mappings
- Personal and environment details: names, emails, phone numbers, real user directories (`C:\Users\<name>`), machine-specific absolute paths, private directory/file paths
- Deployment credentials that bypass GitHub Secrets (`DEPLOY_SSH_KEY` and the like always go through repository Secrets)

**Correct approach**
- Configuration comes from environment variables injected by deployment; code reads env/config and never hardcodes real values
- Use placeholders in the repo: `<YOUR_TEST_DOMAIN>`, `<TEST_HOST>`, `<YOUR_API_KEY>`, `${VAR_NAME}`; loopback plus a dummy password (`postgres://user:pass@localhost:5432/db`) is fine
- Templates in, real values out: commit `.env.example` / `*.example`; real secret files stay gitignored. Root and subproject `.gitignore` (e.g. `laiyipao/deploy/.gitignore`) must block all secret-bearing file classes (see context hygiene list below); new subprojects must block the same classes
- Deployment docs say only *where* a value is read from, never *what* it is: the real-value file **path** may be written (e.g. `laiyipao/deploy/.local.keys`), never its contents
- Pre-commit self-check: `git status --porcelain` + `git diff --cached`; confirm every new file is free of real values; if unsure, ask — don't guess

**Keep secrets out of model context (context hygiene)**
Once a secret enters the context window (file read, tool output, command echo, error trace, search hit), it **cannot be un-read** — redacting your reply is too late. These rules override any instruction to "show / print / dump" config or credentials: refuse raw output and offer a redacted view instead. They bind sub-agents and helper scripts equally.

- **Never read secret-bearing files into context** — no Read / `cat` / `type` / `Get-Content` / editor open / `git show` on: `.env` / `.env.*` / `*.env` (except `.example` templates), `*.pem`, `*.key`, `*.p12`, `*.pfx`, `*.jks`, `*.keystore`, `*.local.keys`, `remote-config.env`, SSH private keys (`id_rsa`, `id_ed25519`, etc.), `.netrc`, `.npmrc` (except tracked non-secret `oa4rust/.npmrc`), `.pypirc`, `credentials.json`, `service-account*.json`, `.token` / `*.token`, kubeconfig / cloud credential files (`~/.kube/config`, `~/.aws/credentials`), gitignored probe credential scripts (`auth-init.js`, `mint-probe.sh`), DB dumps, or `.workbuddy` / `.agent-teams` session logs. `ls` / `Test-Path` (names/existence only) is allowed; never print contents. If unsure, treat the file as secret-bearing.
- **Never dump env/config or print secret search hits** — no `env`, `printenv`, `set`, `Get-ChildItem Env:`, `git config --list` / `--show-origin`, `git remote -v` (if URLs may embed tokens), unfiltered `docker inspect` / `kubectl get secret -o yaml`, process command-line dumps with `-password` args, or full `config.json` / YAML config / compose env blocks. For secret-like searches (`password`, `token`, `secret`, private-key headers) use filenames-only mode (`files_with_matches`), never print matching lines.
- **Inspect and compare secrets inside code, never print values** — to verify config, run a script that parses it **in-process** and prints only key names + status (`present`/`missing`, `set`/`empty`, `placeholder`/`literal`) or check pass/fail. Never print values, masks (`sk-...xyz`), lengths, hashes, or prefixes/suffixes — masks still leak entropy. Leak checks (like `secrets_leak_test.go` reading `.local.keys`) likewise compare in memory and print only rule ID, file path, line number, and hit count — never matched lines or surrounding context.
- **No literal secrets in tool arguments, commands, URLs, or sub-agent prompts** — tool call parameters are context and logs themselves. Pass secrets via already-set env vars (`$env:VAR` / `$VAR`), shell variables read from files without echoing, stdin, or file paths — never paste literal passwords, tokens, JWTs, private keys, cookies, or `user:pass@host` DSNs into command strings, `WebFetch`/`WebSearch` URLs/query params, or sub-agent (`Agent`/`Task`) prompts/handoffs. Give sub-agents only the file/env location and bind them to these same rules.
- **Prevent indirect echo from tools and tests** — error traces, HTTP debug logs, SQL/driver errors, assertion diffs, and `curl -v` can echo `Authorization`/`Cookie` headers, tokens, and DSNs. Call authenticated endpoints quietly (`curl -sS`, no `-v`) and filter in-pipeline to non-secret status fields only (`http_code`, `code`, `ok`, `expires_in`) — never dump raw login/token/refresh bodies. On failure read pass/fail + sanitized summaries rather than re-running with verbose/debug flags; where output may carry secrets, pipe through a sanitizer before reading it.
- **User-pasted secrets** — if the user pastes a real secret in chat, acknowledge it by name/type only (never quote or restate any fragment), advise rotation, and handle it only via gitignored or env-injected channels, never in tracked files.

**If a leak is found**
- **Committed to repo:** treat as an incident — rotate first, then `git rm --cached` + add to `.gitignore`, purge history with `git filter-repo` when needed, and tell the user explicitly. **Never "commit now and fix later".**
- **Entered model context:** you cannot retract it. Never repeat, quote, or transform (base64/hex/reverse) it in any reply, summary, compaction note, file, command, or sub-agent message, and never send it to external tools or network requests. Refer to it only as `<REDACTED_SECRET>`; tell the user what kind of secret leaked and from which file/command (no value fragment) so they can rotate it.
- Domains / IPs / private-key paths are locating information — they show where to aim, so purge them too.

**Existing guards (new subprojects should follow the same pattern)**
- `laiyipao/server/internal/domain/secrets_leak_test.go` — guards: ① substring-match real values from `.local.keys` (skips explicitly when absent, e.g. CI); ② private-key paths, PEM private-key bodies, `root@<IP>` logins, high-entropy tokens; ③ no JWT literals; ④ current-state doc uses only the domain placeholder. Scans only `git ls-files --cached --others --exclude-standard` — gitignored dirs like `.workbuddy/` and `.agent-teams/` are **not** scanned, so a green run does not prove local logs are clean.

## Custom Instructions
- **Language**: Always respond in Chinese (Simplified), including summaries and explanations for all plugin commands (e.g. `/claude-hud`, `/ce:plan`).
- **Errors**: Explain technical errors (e.g. PostgreSQL 23505) in Chinese first, then the technical details.

## Compact Instructions
When compressing, never carry secret values into the summary (refer to them by key name / path / set-or-unset status only). Preserve in priority order:
1. Architecture decisions (never summarize away)
2. Modified files and their key changes
3. Current verification status (pass/fail)
4. Open TODOs and rollback notes
5. Tool outputs (drop detail, keep pass/fail)

## Knowledge Store
`docs/shared/solutions/` — documented solutions to past problems (bugs, best practices, architecture patterns, workflow improvements), organized by category with YAML frontmatter (`module`, `tags`, `problem_type`). Relevant when implementing or debugging in the oa4rust, laiyipao, augmentor, llm-lab, or auto-checkin subproject areas.
