# 2026-12-20 R595 考勤明细真实打卡时间契约收口

- 任务：t812（attempt 2），note 088 分诊表 #21（P1）
- 指定行文件：`apps/desktop/src/views/R595.attendanceDetailRealTime.contract.test.ts`（目标 AttendanceApp.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 088 / 134；未碰 `.local.keys`；未 git 操作。

## 背景与判定口径

分诊表 #21 标"0 条断言"是脚本漏判（同 t797 Settings.business 情况）：本测试用 `expect(guard('Gx').run(SRC)).toBe('')` 间接形式 + `new Function` 提取源码函数体执行，脚本只识别 `expect(source).toContain(...)` 故判 0。实际结构：6 个守卫（G1–G6）+ 基线 + 4 个内置变异元测试，共 11 it，`@vitest-environment node`。

参照同族先例 t735（note 088 第 47 行 AttendanceApp.appealRefresh）：AttendanceApp.vue 2408 行、数十个 api 调用 + onMounted + vue-query，整页挂载 mock 成本极高；该先例对函数体源码断言采取"保留 + 外部注入证明、无内置元测试"。本单沿用此判定。

## 逐条判定（G1–G6）

| 守卫 | 原断言形态 | 判定 | 理由 / 覆盖 |
|---|---|---|---|
| G1 说明行 | 语义关键词 `includes('打卡记录')` / `not includes('暂不提供'/'不提供')` | **保留** | 已是语义级、对空白不敏感；jsdom 真挂载需整页 mock，成本高；行为即"说明行文本"，本守卫直接验之 |
| G2 三列 | 精确模板 needle `src.includes("{{r.checkInTime||'—'}}")` 等 3 条 + 伪造值正则 + 前端推算正则 + 默认时间负向 | **保留，精确 needle → 容忍空白/引号正则** | 三条模板插值 needle 改 `/\{\{\s*r\.checkInTime\s*\|\|\s*['"]—['"]\s*\}\}/` 等；伪造值/推算/默认时间已是正则或负向，保持 |
| G3 工时 | `new Function` 提取 `workHoursText` 函数体执行，断言 `483→'483 分钟'`/null/undefined→'—'/0→'0 分钟' | **保留（调用级行为断言）** | 已是执行真实函数体的行为测试，非源码文本；无需改 |
| G4 月份 | `new Function` 提取 `onMonthChange` 执行，断言 page 2→1、loadData 调用 1 次 | **保留（行为断言）** | 同上 |
| G5 总数 | `new Function` 提取 `.then` 解包块执行，断言 `count:45→totalPages=3` | **保留（行为断言）** | 同上 |
| G6 总条数/指标卡 | `tpl.includes('data-testid="attendance-detail-total"')`、`'{{totalCount}}'`、`'totalCount.value = total'` 三条精确 needle + computed 派生正则 | **保留，三条精确 needle → 容忍空白/引号正则** | 改 `/data-testid\s*=\s*["']attendance-detail-total["']/`、`/\{\{\s*totalCount\s*\}\}/`、`/totalCount\.value\s*=\s*total\b/`；computed 派生正则保持 |
| 基线 | `failuresOf(SRC)).toEqual([])` | 保留 | 聚合守卫 |
| 4× 变异元测试 | `replaceOnce` 改源码字符串 → 断言 `failuresOf` 精确判红（内存变异） | **删除** | 覆盖者 = 外部注入反证（改真实源文件 → 实跑 vitest → 判红 → SHA 还原），比内存变异更贴近真实、且不依赖测试内 replaceOnce 锚点 |

改写后：7 it（基线 + G1–G6），删除 4 个内置变异元测试与 `replaceOnce` 辅助函数。

## 外部注入反证（改真实源文件 → 实跑判红 → SHA256 还原）

源文件 `AttendanceApp.vue` SHA256 基准 `383934EEDD3F865BEF40D24DBE86FA2B8C70E566FBB3A8BCFF737530DDD199AE`。

| 注入 | 变异 | 结果 | SHA |
|---|---|---|---|
| G1 | 说明行末尾改「本页暂不提供。」 | 只红基线 + ①（2 failed） | 还原一致 |
| G2 | `{{r.checkInTime||'—'}}` → `\|\|'09:00'` | 只红基线 + ② | 还原一致 |
| G3 | `` return `${value} 分钟` `` → `return String(value)` | 只红基线 + ③ | 还原一致 |
| G4 | 删 `page.value = 1` | 只红基线 + ④ | 还原一致 |
| G5 | `r?.count ?? list.length` → `list.length` | 只红基线 + ⑤ | 还原一致 |
| G6 | `totalCount.value = total` → `void total` | 只红基线 + ⑥ | 还原一致 |

六组均 `EXIT=1`，每组精确红"基线 + 对应守卫 it"两个、其余守卫绿；`finally` 还原后 SHA256 均等于基准。

## 格式无关证明（只改空白/引号）

对源码做等价格式变异（模板插值加空格、属性 `="` → ` = '`、`totalCount.value=total` 去空格），行为不变：
- 6 个旧精确 needle（3 条 cells + testid + `{{totalCount}}` + `totalCount.value = total`）命中数 **0**（旧精确断言会红）
- 新正则断言：`Tests 7 passed (7)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/views/R595.attendanceDetailRealTime.contract.test.ts`（原 11 it / 改写后 7 it） | 11 passed / 7 passed，exit 0 |
| 6 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（= `tsc --noEmit`） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；`AttendanceApp.vue` 源文件无残留（六组注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行 #21 的契约断言已收口：G3/G4/G5 调用级行为断言保留；G1 语义守卫保留；G2/G6 的 6 条脆弱精确 needle 改为容忍空白/引号的正则；4 个内置变异元测试删除、覆盖者 = 外部注入反证。六组注入精确红 + SHA 还原、格式无关证明通过。
