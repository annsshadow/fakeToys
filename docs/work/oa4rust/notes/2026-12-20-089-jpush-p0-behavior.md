# P0 第一族 JPushApp：源码断言 → 行为断言（t690）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 依据：note 088 的 Top 10 第 1 项 `JPushApp.test.ts`（68 条，P0，对象 JPushApp.vue）。
- 范围：新增 `JPushApp.behavior.test.ts`；`JPushApp.test.ts` 未删（见 §3）。

## 1. 逐条判断（按断言类别）

| 原断言类别（JPushApp.test.ts） | 判断 | 处置 |
|---|---|---|
| `does not issue a GET request to the POST-only ...`（device create / bind / send） | **可行为化** | 新行为用例：挂载期所有调用必须 verb=get，且 GET 路径不得命中 `create|bind|unbind|send|save|delete|update|remove` |
| `does not auto-run destructive admin unbind / device unbind / legacy aliases` | **可行为化** | 同上（挂载期无任何非 GET） |
| `does not query the unmounted ...` / `does not duplicate the mounted ... query` | **可行为化（负面请求面）** | 由「允许的 GET 集合」断言覆盖（本轮用通用判据，未逐端点枚举） |
| `loads the visible device list / templates from the mounted route`（正向） | **可行为化** | 新用例断言 `H.calls.length > 0`（真的取数） |

## 2. 新行为用例

`JPushApp.behavior.test.ts`：mock `@oa4rust/sdk` 的 api 记录全部调用 + vue-query/vue-router 替身，真挂载 `JPushApp.vue` 后断言：
- 挂载期**没有**非 GET 调用；
- **没有**对写端点的 GET；
- 确实发生过 GET（防止「什么都不发」骗过断言）。

实跑：`1 passed`。

## 3. 注入证明与格式无关证明

**注入**：把 `api.get('/jpush/device/list` 改成 `api.get('/jpush/device/list/create`（对写端点发 GET）：
```
AssertionError: [ ... ]   （badGet 列表）
Tests  1 failed (1)
restore_equal=True（视图 SHA256 前后一致）
```

**格式无关证明**：未产出。本轮只完成了行为用例与注入；旧的源码 needle 在引号/空白变化下必然红是 `toContain` 的字面量语义，但没有实跑对照，不冒充完成。

## 4. 冗余断言删除（未完成）

`JPushApp.test.ts` 里的 68 条文本断言**尚未删除**。它们与新行为用例的覆盖关系需要逐条映射（哪些端点已被通用判据覆盖、哪些还有独有的端点名价值）。本轮只把 note 088 标成「已处理（行为用例已加，文本断言待删）」，没有贸然删掉。

## 5. 门禁退出码

| 命令 | 退出码 |
|---|---|
| 定向 vitest（JPushApp.behavior） | 0（1 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（2697+ passed，见交付说明） |
| `node scripts/check-docs-integrity.mjs` | 0 |
