// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/** 第 86 轮：docs-integrity 门禁的**注入式自测**。
 *
 * 光「跑绿了」不证明门禁有效 —— 一个永远返回 0 的脚本也是绿的。
 * 这里给每一类判据各注入一份**必须被判失败**的夹具，断言它确实红：
 *   ① module 指向不存在的路径          → 必须 FAIL 并点名该 token
 *   ② 残留旧前缀 docs/solutions/        → 必须 FAIL
 *   ③ 互链指向不存在的文件             → 必须 FAIL
 *   ④ 反静默：没有任何 module 字段      → 必须 FAIL（判据失效不能被当成通过）
 *   ⑤ 反静默：没有任何互链              → 必须 FAIL
 *   ⑥ 对照组：干净的夹具               → 必须 PASS（否则上面的红都是噪声）
 *
 * 夹具通过 DOCS_INTEGRITY_SOLUTIONS 注入，真实 docs/ 目录零改动。
 */

import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { test } from "node:test";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const SCRIPT = join(ROOT, "scripts", "check-docs-integrity.mjs");

/** 在临时目录里造一份 solutions 夹具，返回其路径。 */
function fixture(files) {
  const dir = mkdtempSync(join(tmpdir(), "docs-integrity-"));
  for (const [name, body] of Object.entries(files)) {
    const p = join(dir, name);
    mkdirSync(dirname(p), { recursive: true });
    writeFileSync(p, body, "utf8");
  }
  return dir;
}

function run(dir) {
  const r = spawnSync(process.execPath, [SCRIPT], {
    cwd: ROOT,
    encoding: "utf8",
    timeout: 60_000,
    env: { ...process.env, DOCS_INTEGRITY_SOLUTIONS: dir },
  });
  if (r.error) throw r.error;
  return r;
}

const FM = (module) => `---\ntitle: "x"\nmodule: ${module}\n---\n\n# body\n`;

test("module 指向不存在的路径 → FAIL 并点名", () => {
  const dir = fixture({ "a.md": FM("does/not/exist/anywhere") });
  try {
    const r = run(dir);
    assert.equal(r.status, 1, `期望 exit 1，实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /module 失效/);
    assert.match(r.stdout, /does\/not\/exist\/anywhere/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("module 指向真实路径 → PASS（对照组）", () => {
  const dir = fixture({ "a.md": FM("docs/shared/solutions") });
  try {
    const r = run(dir);
    assert.equal(r.status, 0, `期望 exit 0，实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /失效 0/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("残留旧前缀 docs/solutions/ → FAIL", () => {
  const dir = fixture({ "a.md": `${FM("docs/shared/solutions")}\n见 \`docs/solutions/best-practices/x.md\`\n` });
  try {
    const r = run(dir);
    assert.equal(r.status, 1, `期望 exit 1，实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /残留旧路径前缀/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("互链指向不存在的文件 → FAIL 并点名", () => {
  const dir = fixture({
    "a.md": `${FM("docs/shared/solutions")}\n见 \`docs/shared/solutions/best-practices/ghost.md\`\n`,
  });
  try {
    const r = run(dir);
    assert.equal(r.status, 1, `期望 exit 1，实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /互链失效/);
    assert.match(r.stdout, /ghost\.md/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("反静默：没有任何 module 字段 → FAIL（判据失效不能放行）", () => {
  const dir = fixture({ "a.md": "---\ntitle: \"x\"\n---\n\n# body\n" });
  try {
    const r = run(dir);
    assert.equal(r.status, 1, `期望 exit 1，实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /没有.*module|判据失效/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("零互链 → PASS（零死链不是失败；逼人加假链接才是坏门禁）", () => {
  const dir = fixture({ "a.md": FM("docs/shared/solutions") });
  try {
    const r = run(dir);
    assert.equal(r.status, 0, `期望 exit 0，实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /0 条互链/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("空目录 → FAIL（目录被移走不能当成干净）", () => {
  const dir = mkdtempSync(join(tmpdir(), "docs-integrity-"));
  try {
    const r = run(dir);
    assert.equal(r.status, 1, `期望 exit 1，实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /没有 \.md|判据失效/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("自由文本 module（中文/括号/通配符）不被当成路径断言", () => {
  const dir = fixture({
    "a.md": FM("oa4rust/backend（Cargo workspace） + 全仓 + docs/*.md"),
    "b.md": `${FM("general")}\n见 \`docs/shared/solutions/best-practices/x.md\`\n`,
  });
  try {
    const r = run(dir);
    // 只应因为 b.md 的互链不存在而失败，而不是因为 a.md 的中文自由文本
    assert.equal(r.status, 1, `期望 exit 1（仅因互链），实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /互链失效/);
    assert.doesNotMatch(r.stdout, /module 失效/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("正文里 docs/ 开头的死路径 → FAIL", () => {
  const dir = fixture({
    "a.md": `${FM("docs/shared/solutions")}\n见 \`docs/shared/solutions/ghost.md\`\n`,
  });
  try {
    const r = run(dir);
    assert.equal(r.status, 1, `期望 exit 1，实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /正文路径不存在/);
    assert.match(r.stdout, /ghost\.md/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("正文死路径但同行标注「已移除」→ PASS（历史陈述豁免）", () => {
  const dir = fixture({
    "a.md": `${FM("docs/shared/solutions")}\n- （已移除）原 docs/shared/solutions/ghost.md 的方法论仍适用\n`,
  });
  try {
    const r = run(dir);
    assert.equal(r.status, 0, `期望 exit 0，实际 ${r.status}\n${r.stdout}`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("豁免不跨行：标注在别的行不能洗白死路径", () => {
  const dir = fixture({
    "a.md": `${FM("docs/shared/solutions")}\n- 这条已移除\n- 见 \`docs/shared/solutions/ghost.md\`\n`,
  });
  try {
    const r = run(dir);
    assert.equal(r.status, 1, `期望 exit 1，实际 ${r.status}\n${r.stdout}`);
    assert.match(r.stdout, /正文路径不存在/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("子项目相对路径（不带 docs/ 前缀）不参与判定", () => {
  const dir = fixture({
    "a.md": `${FM("docs/shared/solutions")}\n见 \`api/main.py\` 与 \`web/src/App.tsx\`\n`,
  });
  try {
    const r = run(dir);
    assert.equal(r.status, 0, `期望 exit 0（不该误报子项目相对路径），实际 ${r.status}\n${r.stdout}`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
