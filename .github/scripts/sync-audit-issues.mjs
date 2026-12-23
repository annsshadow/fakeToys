#!/usr/bin/env node
// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";

const token = process.env.GITHUB_TOKEN;
const repository = process.env.GITHUB_REPOSITORY;
const runId = process.env.GITHUB_RUN_ID;
const runNumber = process.env.GITHUB_RUN_NUMBER || runId;
const serverUrl = process.env.GITHUB_SERVER_URL || "https://github.com";
const commitSha = process.env.GITHUB_SHA;
const reportPath = process.env.AUDIT_REPORT_PATH || "weekly-deep-audit-report.md";

if (!token || !repository || !runId || !commitSha) {
  throw new Error("Missing required GitHub Actions environment variables.");
}

const [owner, repo] = repository.split("/");
if (!owner || !repo) throw new Error("GITHUB_REPOSITORY must be owner/repo.");

const apiBase = `https://api.github.com/repos/${owner}/${repo}`;
const headers = {
  Accept: "application/vnd.github+json",
  Authorization: `Bearer ${token}`,
  "X-GitHub-Api-Version": "2022-11-28",
  "Content-Type": "application/json",
};

async function api(method, path, body) {
  const response = await fetch(`${apiBase}${path}`, {
    method,
    headers,
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });
  const text = await response.text();
  let data = null;
  try { data = text ? JSON.parse(text) : null; } catch {}
  if (!response.ok) {
    const message = data?.message || text || response.statusText;
    throw new Error(`GitHub API ${method} ${path} failed (${response.status}): ${message}`);
  }
  return data;
}

async function ensureLabel(name, color, description) {
  try {
    await api("GET", `/labels/${encodeURIComponent(name)}`);
  } catch (error) {
    if (!String(error.message).includes("(404)")) throw error;
    try {
      await api("POST", "/labels", { name, color, description });
    } catch (createError) {
      // A concurrent run may have created the label between GET and POST.
      if (!String(createError.message).includes("(422)")) throw createError;
      await api("GET", `/labels/${encodeURIComponent(name)}`);
    }
  }
}

async function listAllIssues() {
  const all = [];
  for (let page = 1; ; page += 1) {
    const rows = await api("GET", `/issues?state=all&per_page=100&page=${page}`);
    if (!Array.isArray(rows)) throw new Error("GitHub issues API returned an unexpected response.");
    all.push(...rows.filter((item) => !item.pull_request));
    if (rows.length < 100) break;
  }
  return all;
}

function fingerprint(path, title) {
  const normalized = title.toLocaleLowerCase().replace(/[\s\p{P}\p{S}]+/gu, " ").trim();
  return createHash("sha256").update(`${path.toLowerCase()}\n${normalized}`).digest("hex");
}

function parseFindings(markdown) {
  const start = markdown.search(/^## Findings\s*$/m);
  if (start < 0) throw new Error("Report is missing the Findings section.");
  const after = markdown.slice(start).replace(/^## Findings\s*\n/, "");
  const nextSection = after.search(/^## (?!Findings\b)/m);
  const section = nextSection >= 0 ? after.slice(0, nextSection) : after;
  const headingPattern = /^### \[(Critical|High|Medium|Low)\] (.+)$/gm;
  const headings = [...section.matchAll(headingPattern)];
  const findings = [];

  for (let index = 0; index < headings.length; index += 1) {
    const heading = headings[index];
    const blockStart = heading.index;
    const blockEnd = index + 1 < headings.length ? headings[index + 1].index : section.length;
    const block = section.slice(blockStart, blockEnd).trim();
    const severity = heading[1];
    const title = heading[2].trim();
    const locationMatch = block.match(/\*\*代码位置：\*\*\s*`([^\`]+)`/);
    if (!locationMatch) {
      throw new Error(`Finding "${title}" has no parseable code location; refusing to create a low-context issue.`);
    }
    const location = locationMatch[1].trim();
    const filePath = location.replace(/:\d+(?:-\d+)?$/, "");
    const id = fingerprint(filePath, title);
    findings.push({ severity, title, location, filePath, id, block });
  }
  return findings;
}

const markdown = await readFile(reportPath, "utf8");
if (!markdown.startsWith("# Weekly Deep Audit Report")) {
  throw new Error("Audit report has an unexpected title.");
}
const findings = parseFindings(markdown);
const severityColors = {
  Critical: "b60205",
  High: "d93f0b",
  Medium: "fbca04",
  Low: "0e8a16",
};

await ensureLabel("audit-finding", "1d76db", "Confirmed findings from the automated weekly repository audit.");
for (const [severity, color] of Object.entries(severityColors)) {
  await ensureLabel(`severity:${severity.toLowerCase()}`, color, `Audit finding severity: ${severity}.`);
}

const existingIssues = await listAllIssues();
const byFingerprint = new Map();
for (const issue of existingIssues) {
  const match = issue.body?.match(/<!-- fakeToys-audit-finding:v1:([a-f0-9]{64}) -->/);
  if (match) byFingerprint.set(match[1], issue);
}

const reportUrl = `${serverUrl}/${repository}/actions/runs/${runId}`;
const commitUrl = `${serverUrl}/${repository}/commit/${commitSha}`;
let created = 0;
let reopened = 0;
let alreadyTracked = 0;
let skippedNotPlanned = 0;

for (const finding of findings) {
  const marker = `<!-- fakeToys-audit-finding:v1:${finding.id} -->`;
  const issueTitle = `[Audit][${finding.severity}] ${finding.title}`;
  const labels = ["bug", "audit-finding", `severity:${finding.severity.toLowerCase()}`];
  const body = [
    finding.block,
    "",
    "---",
    "",
    "### 审计来源",
    `- **审计运行：** [Weekly deep repository audit #${runNumber}](${reportUrl})`,
    `- **审计提交：** [${commitSha.slice(0, 12)}](${commitUrl})`,
    "- **处理要求：** Agent 应先按当前代码复核问题及触发条件；确认后再提交最小修复和针对性测试。此 Issue 不代表已授权部署或扩大改动范围。",
    "",
    marker,
  ].join("\n");

  const previous = byFingerprint.get(finding.id);
  if (!previous) {
    const issue = await api("POST", "/issues", { title: issueTitle, body, labels });
    byFingerprint.set(finding.id, issue);
    created += 1;
    console.log(`Created #${issue.number}: ${issueTitle}`);
    continue;
  }

  const currentLabels = (previous.labels || []).map((label) => typeof label === "string" ? label : label.name);
  const missingLabels = labels.filter((label) => !currentLabels.includes(label));
  if (missingLabels.length) {
    await api("POST", `/issues/${previous.number}/labels`, { labels: missingLabels });
  }

  if (previous.state === "closed") {
    if (previous.state_reason === "not_planned" || previous.state_reason === "duplicate") {
      skippedNotPlanned += 1;
      console.log(`Skipped closed #${previous.number} (state_reason=${previous.state_reason}).`);
      continue;
    }
    await api("PATCH", `/issues/${previous.number}`, { state: "open", state_reason: "reopened" });
    await api("POST", `/issues/${previous.number}/comments`, {
      body: `本次审计再次发现该问题，已自动重新打开。\n\n审计运行：[Weekly deep repository audit #${runNumber}](${reportUrl})。`,
    });
    reopened += 1;
    console.log(`Reopened #${previous.number}: ${issueTitle}`);
    continue;
  }

  alreadyTracked += 1;
  console.log(`Already tracked #${previous.number}: ${issueTitle}`);
}

const summary = [
  "### Audit issue sync",
  "",
  `- Formal findings: **${findings.length}**`,
  `- New issues: **${created}**`,
  `- Reopened issues: **${reopened}**`,
  `- Already tracked: **${alreadyTracked}**`,
  `- Skipped (closed as not planned/duplicate): **${skippedNotPlanned}**`,
  "",
  "Only evidence-backed findings are synchronized. Security-sensitive items remain outside the public issue flow.",
].join("\n");
await import("node:fs/promises").then(({ appendFile }) => appendFile(process.env.GITHUB_STEP_SUMMARY, `\n\n${summary}\n`));
