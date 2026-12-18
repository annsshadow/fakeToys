// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 守卫的守卫：验证 coverage-gate.mjs 该绿绿、该红红。
//
// 为什么必须有这个文件：一个判据写反、或者永远返回 pass 的闸门，比没有闸门
// 更糟 —— 它给出「已保护」的假象。本仓在 miniapp 的 vue-tsc 上吃过一次
// 「安静地不检查」的亏（见 laiyipao-ci.yml 的 type-check 探针注释），所以
// 覆盖率门禁也要做变异测试：三条反漂移守卫各有一个「必须红」的用例。
//
// 跑法：node scripts/coverage-gate.test.mjs（CI 里紧跟在门禁之后执行）

import { parseProfile, evaluate } from "./coverage-gate.mjs";

const MOD = "github.com/laiyipao/server";

let bad = 0;
function check(name, res, wantOk) {
  const ok = res.ok === wantOk;
  if (!ok) bad++;
  console.log(`  ${ok ? "PASS" : "FAIL"}  ${name}`);
  const detail = wantOk ? "" : ` → ${res.failures.join(" | ")}`;
  console.log(
    `        ok=${res.ok} 期望=${wantOk} 合计=${res.pct.toFixed(2)}%（${res.covered}/${res.total}）${detail}`,
  );
}

/** 断言布尔条件（用于不经过 evaluate 的细粒度检查）。 */
function checkCond(name, cond, detail) {
  if (!cond) bad++;
  console.log(`  ${cond ? "PASS" : "FAIL"}  ${name}`);
  if (!cond && detail) console.log(`        ${detail}`);
}

/** 造一行 profile：<pkg>/<file>:1.1,2.2 <stmts> <count> */
function pl(pkg, file, stmts, count) {
  return `${MOD}/${pkg}/${file}:1.1,2.2 ${stmts} ${count}`;
}

/**
 * 造「total 条语句里只有 covered 条被执行」的包。
 *
 * profile 的第三个字段是**执行次数**：count>0 的块整块计入已覆盖语句，
 * 所以「17/480」必须写成「17 条 count=1 + 463 条 count=0」两块，
 * 不能写成一行 `480 17`（那表示 480 条全部被执行过 17 次）。
 */
function plPartial(pkg, file, covered, total) {
  const lines = [];
  if (covered > 0) lines.push(pl(pkg, file, covered, 1));
  if (total - covered > 0) lines.push(pl(pkg, file, total - covered, 0));
  return lines.join("\n");
}

function profile(...lines) {
  return "mode: atomic\n" + lines.join("\n") + "\n";
}

function scope(...rows) {
  return "# 合成清单（测试用）\n" + rows.join("\n") + "\n";
}

// ── A 基线：无排除、全绿 ───────────────────────────────────────────────
console.log("=== A 基线 ===");
check(
  "A 两个包各 10 条语句全覆盖 → 放行",
  evaluate(profile(pl("a", "a.go", 10, 3), pl("b", "b.go", 10, 1)), scope()),
  true,
);

// ── B 守卫 1：零覆盖包不在清单里，必须红 ───────────────────────────────
console.log("=== B 守卫1：零覆盖包必须进清单 ===");
check(
  "B 未列出的 cmd/tool 0 覆盖（20 条语句）→ 拦下并点名",
  evaluate(
    profile(pl("internal/svc", "svc.go", 20, 5), pl("cmd/tool", "main.go", 20, 0)),
    scope(),
  ),
  false,
);

// 反例：进清单且带理由 → 放行，且**不计入分母**（分母只剩 internal/svc 的 20 条）。
{
  const res = evaluate(
    profile(pl("internal/svc", "svc.go", 20, 5), pl("cmd/tool", "main.go", 20, 0)),
    scope("cmd/tool  # 无测试的运维工具，CI 不执行它"),
  );
  check("B2 同一个零覆盖包进清单（带理由）→ 放行", res, true);
  checkCond(
    "B3 排除包不计入分母（20/20 = 100%）",
    res.total === 20 && res.covered === 20,
    `实际 ${res.covered}/${res.total}`,
  );
}

// ── C 守卫 2：清单里的包一旦有覆盖，必须红 ─────────────────────────────
console.log("=== C 守卫2：清单陈旧必须红 ===");
check(
  "C 清单里的包实际 50% 覆盖 → 拦下并提示从清单删除",
  evaluate(
    profile(pl("internal/svc", "svc.go", 20, 5), pl("cmd/tool", "main.go", 4, 2)),
    scope("cmd/tool  # 曾是零覆盖工具"),
  ),
  false,
);

// ── D 守卫 3：清单里的包已不存在，必须红 ───────────────────────────────
console.log("=== D 守卫3：清单指向不存在的包必须红 ===");
check(
  "D 清单里有 cmd/ghost，profile 里没有 → 拦下",
  evaluate(profile(pl("internal/svc", "svc.go", 20, 20)), scope("cmd/ghost  # 已删除的包")),
  false,
);

// ── E 清单本身的格式守卫 ──────────────────────────────────────────────
console.log("=== E 清单格式 ===");
check(
  "E1 排除行没有理由 → 拦下",
  evaluate(profile(pl("cmd/tool", "main.go", 5, 0)), scope("cmd/tool")),
  false,
);
check(
  "E2 同一个包出现两次 → 拦下",
  evaluate(profile(pl("cmd/tool", "main.go", 5, 0)), scope("cmd/tool  # 理由一", "cmd/tool  # 理由二")),
  false,
);

// ── F 阈值边界（整数比较，85.99 不许四舍五入成 86） ───────────────────
console.log("=== F 阈值 86% ===");
check(
  "F1 恰好 86.0%（172/200）→ 放行",
  evaluate(profile(pl("internal/svc", "a.go", 172, 2), pl("internal/svc", "b.go", 28, 0)), scope()),
  true,
);
check(
  "F2 85.5%（171/200）→ 拦下",
  evaluate(profile(pl("internal/svc", "a.go", 171, 2), pl("internal/svc", "b.go", 29, 0)), scope()),
  false,
);
check(
  "F3 恰好低于新阈值 85.99%（8599/10000）→ 拦下（不得四舍五入成 86）",
  evaluate(
    profile(pl("internal/svc", "a.go", 8599, 2), pl("internal/svc", "b.go", 1401, 0)),
    scope(),
  ),
  false,
);

// ── G 异常输入 ────────────────────────────────────────────────────────
console.log("=== G 异常输入 ===");
check("G1 空 profile → 拦下（门禁拿不到数据）", evaluate("mode: atomic\n", scope()), false);
{
  const crlf = "mode: atomic\r\n" + pl("internal/svc", "svc.go", 20, 20) + "\r\n";
  const res = evaluate(crlf, scope());
  check("G2 CRLF 换行（Windows 生成的 profile）→ 仍能解析并放行", res, true);
}

// parseProfile 的聚合口径：count>0 才计入已覆盖语句数。
{
  const m = parseProfile(profile(pl("x", "a.go", 3, 1), pl("x", "a.go", 2, 0), pl("x", "b.go", 5, 0)));
  const s = m.get("x");
  checkCond(
    "G3 同包多文件聚合：covered=3 / total=10",
    s.covered === 3 && s.total === 10,
    `实际 covered=${s.covered} total=${s.total}`,
  );
}

// ── H 豁免 + 已部分覆盖：显式登记覆盖上限 ─────────────────────────────
// 背景：cmd/smoke_restore 是恢复库演练工具，t158 给其中「与结算面同源」的
// levelFor/replayHash 补了真实单测，于是它不再是 0 覆盖（17/480 = 3.5%）。
// 守卫 2 的口径「有覆盖就必须删行」在这里二选一都错：删行会把 480 条
// 恢复产物专属语句压进分母，无条件放宽又会让所有陈旧豁免永久合法。
// 结论是把它表达成**登记过的事实**：行上写一个上限，超过上限才红。
console.log("=== H 豁免带上限：部分覆盖显式登记 ===");
check(
  "H1 清单行带上限 5%，实测 3.54%（17/480）→ 放行（且不计入分母）",
  evaluate(
    profile(pl("internal/svc", "svc.go", 20000, 18000), plPartial("cmd/smoke_restore", "main.go", 17, 480)),
    scope("cmd/smoke_restore 5  # 恢复库巡检；单测只覆盖 levelFor/replayHash"),
  ),
  true,
);
check(
  "H2 同样的部分覆盖但**没登记上限** → 仍必须红（不无条件放宽守卫 2）",
  evaluate(
    profile(pl("internal/svc", "svc.go", 20000, 18000), plPartial("cmd/smoke_restore", "main.go", 17, 480)),
    scope("cmd/smoke_restore  # 恢复库巡检"),
  ),
  false,
);
check(
  "H3 实测超过登记上限（50% > 5%）→ 红（豁免不得永久陈旧）",
  evaluate(
    profile(pl("internal/svc", "svc.go", 20000, 18000), plPartial("cmd/smoke_restore", "main.go", 240, 480)),
    scope("cmd/smoke_restore 5  # 恢复库巡检"),
  ),
  false,
);
check(
  "H4 上限不是数字 → 红（格式错误，不静默当成包名）",
  evaluate(
    profile(plPartial("cmd/smoke_restore", "main.go", 17, 480)),
    scope("cmd/smoke_restore abc  # 恢复库巡检"),
  ),
  false,
);
check(
  "H5 上限越界（101）→ 红",
  evaluate(
    profile(plPartial("cmd/smoke_restore", "main.go", 17, 480)),
    scope("cmd/smoke_restore 101  # 恢复库巡检"),
  ),
  false,
);
check(
  "H5b 上限写成十六进制（0x10）→ 红（只接受十进制，不静默解释成 16）",
  evaluate(
    profile(plPartial("cmd/smoke_restore", "main.go", 17, 480)),
    scope("cmd/smoke_restore 0x10  # 恢复库巡检"),
  ),
  false,
);
{
  const res = evaluate(
    profile(plPartial("cmd/smoke_restore", "main.go", 17, 480)),
    scope("cmd/smoke_restore 5  # 恢复库巡检"),
  );
  checkCond(
    "H6 上限被解析进 entries（maxPct=5）",
    res.entries[0] && res.entries[0].maxPct === 5,
    `实际 ${res.entries[0] && res.entries[0].maxPct}`,
  );
}

console.log(bad === 0 ? "\n全部用例通过" : `\n${bad} 个用例失败`);
process.exit(bad === 0 ? 0 : 1);
