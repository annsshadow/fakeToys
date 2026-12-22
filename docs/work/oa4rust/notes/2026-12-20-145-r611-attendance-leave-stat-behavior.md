# 2026-12-20 R611 考勤请假统计断言收口

- 任务：t814（attempt 2），note 088 分诊表 #23（P1，标"0 条断言"）
- 指定行文件：`apps/desktop/src/views/R611.attendanceLeaveStat.contract.test.ts`（目标 AttendanceApp.vue）
- 纪律：只改该族测试 + 本 note；未编辑 note 088 / 134；未碰 `.local.keys`；未 git 操作。

## 背景与判定口径

分诊表 #23 标"0 条断言"是脚本漏判（同 t797/t812）：本测试用 `if (!src.includes(...)) return '...'` 守卫 + `expect(guard('Gx').run(SRC)).toBe('')` 间接形式 + `new Function` 提取源码函数体执行，脚本只识别 `expect(source).toContain(...)` 故判 0。实际结构：5 个守卫（G1–G5）+ 基线 + 3 个内置变异元测试，共 9 it，`@vitest-environment node`。基线 9 passed。

参照同族先例 t812（note 144，AttendanceApp.vue 2408 行、整页挂载 mock 成本高）：对函数体源码断言采取"保留 + 外部注入证明、无内置元测试"。本单沿用此判定。

## 逐条判定（G1–G5）

| 守卫 | 原断言形态 | 判定 | 理由 / 覆盖 |
|---|---|---|---|
| G1 | `src.includes('leaveRows = ref<...>([])')` + `block.includes("api.post('/...leave/list...', {})")` 两条精确 needle | **保留，精确 needle → 容忍空白/引号正则** | 响应式状态声明 + HTTP 端点接线，jsdom 无法断言；用 `/leaveRows\s*=\s*ref\s*<[^\n]*?>\s*\(\s*\[\s*\]\s*\)/` 与 `/api\.post\s*\(\s*['"]\/...\/50['"]\s*,\s*\{\s*\}\s*\)/` |
| G2 | `src.includes("queryKey: ['att', 'leaves', month]")` 精确 needle | **保留，精确 needle → 容忍空白/引号正则** | vue-query 按月重载配置，jsdom 无法断言；`/queryKey\s*:\s*\[\s*['"]att['"]\s*,\s*['"]leaves['"]\s*,\s*month\s*\]/` |
| G3 | `new Function` 提取 `monthPrefixOf` + `isLeaveInMonth` 执行，跨月/当月/非本月/重复计数 4 断言 | **保留（调用级行为断言）** | 已是执行真实函数体的行为测试，非源码文本 |
| G4 | `new Function` 提取 `deriveAttendanceStats` 执行，请假数/status=3 兼容/四卡顺序 4 断言 | **保留（调用级行为断言）** | 同上 |
| G5 | `src.includes('deriveAttendanceStats(records.value, leaveRowsForMonth.value)')` 精确 needle | **保留，精确 needle → 容忍空白/引号正则** | 统计调用接线，jsdom 无法断言；`/deriveAttendanceStats\s*\(\s*records\.value\s*,\s*leaveRowsForMonth\.value\s*\)/` |
| 3× 变异元测试 | `replaceOnce` 改内存源码字符串 → `failuresOf` 判红 | **删除** | 覆盖者 = 外部注入反证（改真实源文件 → 实跑 vitest → 判红 → SHA 还原），比内存变异更贴近真实、不依赖测试内 replaceOnce 锚点 |

改写后：8 独立 it（基线 + a–g），删除 3 个内置变异元测试 + `replaceOnce` + `leaveQueryBlock` 辅助函数。每个保留原意独立 it：a=G1、b=G2、c=G4 纯函数 leaves 数、d=G3、e=G4 无请假为 0、f=G5、g=G4 四卡顺序与兼容口径。

关键修正：初版 G1 正则用 `[^;]*?`（可跨行），导致 G1a 注入（ref 声明改 null）后仍匹配后续某处 `([])` → 假阴性（注入没红）。收紧为 `[^\n]*?`（不跨行）后 G1a 精确红。此为测试自身缺陷，非掩盖。

## 外部注入反证（改真实源文件 → 实跑判红 → SHA256 还原）

源文件 `AttendanceApp.vue` SHA256 基准 `383934EEDD3F865BEF40D24DBE86FA2B8C70E566FBB3A8BCFF737530DDD199AE`。

| 注入 | 变异 | 精确红 | SHA |
|---|---|---|---|
| G1a | `leaveRows = ref<...>([])` → `(null as any)` | 基线 + a | 还原一致 |
| G1b | `api.post('/...leave/list...', {})` → `api.get(...)` | 基线 + a | 还原一致 |
| G2 | `queryKey: ['att', 'leaves', month]` → 去掉 month | 基线 + b | 还原一致 |
| G3 | `const end = monthPrefixOf(row.end_time ?? ...)` → `''` | 基线 + d | 还原一致 |
| G4 | `leaveCount = leaves.length > 0 ? ... : leave.length` → `leave.length` | 基线 + c + g | 还原一致 |
| G5 | `deriveAttendanceStats(records.value, leaveRowsForMonth.value)` → 单参 | 基线 + f | 还原一致 |

六组均 `EXIT=1`，每组精确红"基线 + 对应守卫 it"，其余守卫绿；`finally` 还原后 SHA256 均等于基准。

## 格式无关证明（只改空白/引号）

对源码做等价格式变异（ref 泛型加空格、api.post 改双引号加空格、queryKey 数组加空格、统计调用加空格），行为不变：
- 4 个旧精确 needle 命中数 **0**（旧精确断言会红）
- 新正则断言：`Tests 8 passed (8)`，`FORMAT_PROOF_EXIT=0`（全绿）
- 还原 SHA256 一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/views/R611.attendanceLeaveStat.contract.test.ts`（原 9 it / 改写后 8 it） | 9 passed / 8 passed，exit 0 |
| 6 组外部注入 + 格式无关 | 各 exit 1 / 格式证明 exit 0，SHA 还原一致 |
| `npm run typecheck`（= `tsc --noEmit`） | exit 0 |
| `node scripts/check-docs-integrity.mjs`（写入本 note 后） | 58 份 solutions、失效 0，DOCS_EXIT=0 |

工作树核对：`git status --short` 仅目标测试文件 M + 新 note ??；`AttendanceApp.vue` 源文件无残留（六组注入 + 格式变异均已还原，SHA 一致）。

## 结论

指定行 #23 的契约断言已收口：G3/G4 调用级行为断言保留；G1/G2/G5 的 4 条脆弱精确 needle 改为容忍空白/引号的正则；3 个内置变异元测试删除、覆盖者 = 外部注入反证。六组注入精确红 + SHA 还原、格式无关证明通过。
