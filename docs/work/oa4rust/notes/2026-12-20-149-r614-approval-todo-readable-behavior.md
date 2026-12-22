# 2026-12-20 R614 待我审批应用/流程可读断言收口

- 任务：t824（attempt 2），note 088 分诊表 #33（P1，标"0 条断言"，170 行）
- 指定行文件：`apps/desktop/src/views/R614.approvalTodoReadable.contract.test.ts`（目标 ApprovalTodo.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 088 / 134；未碰 `.local.keys`；未 git 操作。

## 背景与判定口径

分诊表 #33 标"0 条断言"是脚本漏判（同前序多单）：守卫用 `expect(guard('Gx').run(SRC)).toBe('')` + `new Function` 提取函数体执行间接形式，脚本只识别 `expect(source).toContain(...)` 故判 0。原测试 10 it：G1-G4 显示函数行为 + G5 模板接线（4 条源码文本）+ 基线 + ①-⑥ 展示函数断言 + 反证 ①②③（内存变异元测试），`@vitest-environment node`。参照同族 t814（R611）/t820（R523），displayFn 提取真实函数体执行属调用级行为断言。

## 逐条判定

| 原断言 | 判定 | 覆盖 / 理由 |
|---|---|---|
| G1-G4 + 正向①-⑤（seed 映射中文/空串+缺失→—/未知原样/中文原样） | **保留（调用级行为断言）** | `new Function` 提取真实 `displayApprovalName` 函数体执行，非源码文本；每原意独立 it |
| G5-行100/101 模板接线 `应用：{{ displayApplicationName(item) }}` / `流程：{{ displayProcessName(item) }}` | **保留，精确 needle → 容忍空白/引号正则** | 模板接线，jsdom 从结果难断言模板写法形态；`APP_FMT_RE` / `PROC_FMT_RE` |
| G5-行102/103 负向 `String(item.applicationName ?? '—')` / `String(item.processName ?? '—')` | **保留，精确 needle → 容忍空白/引号正则** | 防直出机器键旧写法；`APP_RAW_RE` / `PROC_RAW_RE` 断言 `not` 命中 |
| 反证 ①②③（内存变异元测试，replaceOnce） | **删** | 覆盖者 = 外部注入反证（改真实源文件 → 实跑 vitest → 判红 → SHA 还原），比内存变异更贴近真实、不依赖测试内 replaceOnce 锚点 |

改写后 6 独立 it（基线 + ①-⑤），删除 3 个内置变异元测试 + `replaceOnce`。

## 外部注入反证（改真实源文件 → 实跑判红 → SHA256 还原）

源文件 `ApprovalTodo.vue` SHA256 基准 `26B5B94F7C244147BA29695CC146F9101DBF836E5BA5A9407613A1139FF611EC`。

| 注入 | 变异 | 精确红 | SHA |
|---|---|---|---|
| seed_map | `APPROVAL_NAME_LABELS` 删 seed 映射 | 基线 + ① | 还原一致 |
| empty_guard | 删 `if (!key) return '—'` | 基线 + ② | 还原一致 |
| unknown_force | `?? value` → `?? '—'` | 基线 + ③ ④ | 还原一致 |
| app_bare | 应用列 `displayApplicationName(item)` → `item.applicationName` | 基线 + ⑤ | 还原一致 |
| proc_bare | 流程列 `displayProcessName(item)` → `item.processName` | 基线 + ⑤ | 还原一致 |

各 `EXIT=1`、精确红对应守卫 it、其余绿；`finally` 还原后 SHA 均等于基准。`unknown_force` 红 ③④ 合理：未知值与中文原值都走 `APPROVAL_NAME_LABELS[key] ?? value` 同一回退分支。

## 格式无关证明（只改空白/引号）

模板接线做等价格式变异（`{{ }}` 内加空格），行为不变：
- 2 个旧精确 needle 命中数 **0**（旧精确断言会红）
- 新正则断言：`Tests 6 passed (6)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/views/R614.approvalTodoReadable.contract.test.ts`（原 10 it / 改写后 6 it） | 6 passed，exit 0 |
| 5 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（= `tsc --noEmit`） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；`ApprovalTodo.vue` 源文件无残留（各注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行 #33 的契约断言已收口：G1-G4 调用级行为断言 + ①-⑤ 展示函数断言保留；G5 的 4 条脆弱精确 needle（2 模板接线 + 2 负向直出）改为容忍空白/引号的正则；3 个内置变异元测试删除、覆盖者 = 外部注入反证。5 组注入精确红 + SHA 还原、格式无关证明通过。
