# R497.processListNames 契约断言转行为断言（t801）

- 分诊行：note 088 剩余 P1 表 #10 `apps/desktop/src/views/R497.processListNames.contract.test.ts`（4 条断言 / 93 行 / 有同族先例）。
- attempt 2，`attempt_id = 25f488aa-e7e2-4492-a41c-2a41942b2cc7`。
- 纪律：只改该族测试与新 note；未编辑 note 088/134（captain 统一批量标注）；未碰 .local.keys；未 git 操作。

## 逐条判断（原 4 个 it）

| 原 it | 断言性质 | 处置 | 依据 |
|---|---|---|---|
| ① 视图复用 processTitle（`from '../utils/processTitle'` / `displayProcessName(` / `not {{ p.name }}` / 搜索 `p.displayName.toLowerCase().includes(kw)`） | 源码文本断言（readFileSync + toContain） | 删除，原意分流 | 接线三条由 ③ 渲染覆盖；搜索一条改为新的真挂载交互 it |
| ② displayProcessName 纯函数 | 真实调用（非源码断言） | 保留 | 纯函数契约，测函数级边界（可读前缀/纯键回退/可读名/空串） |
| ③ 渲染后流程名与时间戳 | SSR 渲染行为断言 | 保留 | `renderToString` 后取 `.process-name`/`.process-time` 文本 |
| ④ 反证：vi.doMock 换恒等函数 | 内存变异元测试 | 删除 | 改由外部注入反证覆盖（真改源码 + SHA 还原） |

- ① 前三条接线断言能被 ③ 覆盖：若视图未复用清洗函数而直出 `p.name`，③ 渲染出的 names 必含内部键 → 断言红。
- ① 搜索那条是 script 表达式，改由真挂载行为覆盖（见下）。
- 无「jsdom 无法断言」项，无保留理由项；无模板接线断言需容忍空白正则（模板接线已由 ③ 的渲染文本覆盖）。

## 改写后行为断言（3 个独立 it）

1. **①displayProcessName**：纯函数边界，保留原样（真实调用）。
2. **②渲染后**：SSR 渲染，流程名 `['S3 流程','未命名流程','报销审批流程']` 且不含 `RAW_KEY`，时间戳截到分钟、无微秒/秒级三连。
3. **③搜索基于清洗后的名称**：真挂载 jsdom（`createApp` + `VueQueryPlugin` 预置 query 缓存 + memory router），输入「报销」→ 只剩报销审批；输入「S3」→ 只剩 S3 流程；输入「iom1ys」（仅存在于清洗前原始键 `s3-process-…-iom1ys`，清洗后显示名「S3 流程」不含它）→ 空列表 + 「没有匹配的流程」。若搜索基于原始名，此用例会命中而非空——精确覆盖原 ① 搜索断言的原意。

 harness 复用同族先例（t756/t797 的 `createApp`/`createSSRApp` + `setQueryData` + router 预置），搜索测试用真 DOM 输入事件而非源码文本。

## 可证伪

- **注入反证**：把 `src/utils/processTitle.ts:47-54` 的 `displayProcessName` 函数体临时换成恒等函数 `return String(name ?? '')` → 3 条断言全部精确红（恒等下内部键 `s3-process-…` / 16 位 hex 重现，`Test Files 1 failed`，`Tests 3 failed`，`INJECT_VITEST_EXIT=1`）；还原后 SHA256 前后均 `9D1D4F4D9626C9A189F41BB79887C46F3F925C33A9967090A405558ECB6B93FD`，`SHA_MATCH=True`。这替代了被删除的 ④ 内存变异元测试——真改源码后三条行为断言同时红，证明断言确实咬住清洗逻辑。
- **格式无关**：把 `StartProcessView.vue` 搜索表达式 `p.displayName.toLowerCase().includes(kw)` 改成带空格 `includes( kw )`（纯空白、语义不变；旧 ① 源码 needle 若仍在必红）→ 新行为断言 3/3 绿（`FMT_VITEST_EXIT=0`），还原后 SHA256 一致。证明新断言咬住行为而非源码文本格式。

## 门禁

- 定向 `cd apps/desktop && npx vitest run src/views/R497.processListNames.contract.test.ts` → 3 passed。
- `npx tsc --noEmit` → exit 0（有代码改动，typecheck 已跑）。
- `node scripts/check-docs-integrity.mjs` → exit 0（58 solutions / 失效 0）。
- 工作树：仅 `R497.processListNames.contract.test.ts` 被改；`StartProcessView.vue` 与 `processTitle.ts` 注入后已还原、SHA 一致，工作树干净。
