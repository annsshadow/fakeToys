# 2026-12-20 R618 草稿箱流程名断言收口

- 任务：t817（attempt 2），note 088 分诊表 #26（P1，标"5 条断言/部分"）
- 指定行文件：`apps/desktop/src/views/R618.draftProcessName.contract.test.ts`（目标 DraftBoxView.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 088 / 134；未碰 `.local.keys`；未 git 操作。

## 背景与逐条判定

分诊表 #26 标"5 条断言/部分"指 ⑦ 的 5 条源码文本断言（行 158-162）。原测试 188 行 / 9 it：正向 ①-⑥ 真 DOM 挂载行为、⑦ 接线 5 条源码文本、反证 ①②③ 内存变异元测试。参照同族先例 t795/t797/t812/t814。

| 原断言 | 判定 | 覆盖 / 理由 |
|---|---|---|
| 正向 ①-⑥（真 DOM 挂载：seed 键→审批流程/空串/缺失/null→—/未知原样/中文原样） | **保留** | 已是行为断言，真机形状全覆盖 |
| ⑦-行158 模板包装精确 needle | **保留，改容忍空白/引号正则** | 模板接线，jsdom 无法从结果断言模板写法形态；`TPL_WRAP_RE` |
| ⑦-行159 not 裸渲染精确 needle | **保留，改容忍空白/引号正则** | 同上；`TPL_BARE_RE` 断言 `not.toMatch` |
| ⑦-行160 函数签名 `displayDraftProcessName(raw?: string\|null): string` | **删** | 源码接线，函数存在/行为由正向 ①-⑥ DOM 结果覆盖；TS 签名类型非运行时契约 |
| ⑦-行161 字段优先级 `processName ?? xprocessName` | **删，改真 DOM 行为 it** | 源码接线可由 DOM 覆盖：新增 ⑦ 别名行（`xprocessName` only）真挂载断言回退 |
| ⑦-行162 空值占位 `return raw \|\| '—'` | **删** | 源码接线，空串/缺失/null→— 由正向 ②③④ DOM 覆盖 |
| 反证 ①②③（内存变异元测试，replaceOnce） | **删** | 覆盖者 = 外部注入反证（改真实源文件 → 实跑 vitest → 判红 → SHA 还原），比内存变异更贴近真实 |

改写后 9 独立 it：①-⑦ 真 DOM 行为（⑦ 为字段优先级新增）+ ⑧⑨ 模板接线正则。删除源码提取辅助（ts/jsOf/extractBlock/displayFn/replaceOnce/DisplayFn）。

## 外部注入反证（改真实源文件 → 实跑判红 → SHA256 还原）

源文件 `DraftBoxView.vue` SHA256 基准 `1F463F73072DF8E33BA8F314364F5BE3DEC680737A80B47F0C8B84F842206DBA`。

| 注入 | 变异 | 精确红 | SHA |
|---|---|---|---|
| TPL_bare | `displayDraftProcessName(draftProcessName(row))` → `draftProcessName(row)` | ① ⑧ ⑨ | 还原一致 |
| seed_map | 删 `'seed-approval-flow': '审批流程'` 映射 | ① | 还原一致 |
| field_priority | draftProcessName 去 `xprocessName` 回退 | ⑦ | 还原一致 |
| DOUBLE_EMPTY | 同时删外层 `return raw \|\| '—'` + 内层 `if (!key) return '—'` | ② ③ ④ | 还原一致 |

各 `EXIT=1`、精确红对应 it、其余绿；`finally` 还原后 SHA 均等于基准。

**关键发现：空值回落是双重防御**——`draftProcessName` 的 `return raw || '—'`（外层）与 `displayDraftProcessName` 的 `if (!key) return '—'`（内层）互相兜底。因此单独注入 `no_empty_guard`（删内层）或 `empty_placeholder`（删外层）均 `EXIT=0` 不判红——这是代码的冗余防御，非测试缺陷；有效反证须同时打破两层（DOUBLE_EMPTY 组），已如实记录。

## 格式无关证明（只改空白/引号）

模板接线做等价格式变异（属性引号 `"`→`'`、`{{ }}` 内与函数调用加空格），行为不变：
- 旧精确 needle 存在性 **False**（旧精确断言会红）
- 新正则断言：`Tests 9 passed (9)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/views/R618.draftProcessName.contract.test.ts`（9 it） | 9 passed，exit 0 |
| 4 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（= `tsc --noEmit`） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；`DraftBoxView.vue` 源文件无残留（各注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行 #26 的契约断言已收口：正向 ①-⑥ DOM 行为保留；⑦ 的 5 条源码文本断言——2 条模板接线改容忍空白/引号正则、3 条函数源码断言删除（覆盖者：DOM 行为 + 新增字段优先级 DOM it）；3 个内存变异元测试删除改外部注入反证。4 组注入精确红 + SHA 还原、格式无关证明通过。双重空值防御导致单层变异不判红已如实记录。
