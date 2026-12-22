# 2026-12-20 R516 草稿箱「继续编辑」router.push 形状转行为断言（t699）

> 任务：t693 已把 R516 ④ 的表单回填半支转为行为断言，剩下「草稿箱点击继续编辑 → router.push 的 query 形状」仍是源码判据。本单把它也行为化。
> 范围：仅 `oa4rust/frontend/apps/desktop/src/views/R516.draftBox.contract.test.ts`、新回归 `DraftBoxView.continueEdit.test.ts`、本 note。不改产品代码。

## 1. 判据与对象

R516 ④ 原第 208 行源码判据：
```js
expect(boxSrc).toContain("void router.push({ path: '/approval/start', query: { draft: id } })")
```
只断言源码里出现这段文本——改坏拼接（如 `draft: 'wrong-id'`）但保留文本形状时它仍绿，无法证伪。对象 `DraftBoxView.vue:79-83` 的 `continueEdit(row)` 是可真挂载的 Vue 组件方法，判据应是**用户点按钮后 router.push 的实参**。判定：**可行为化**，无不可行为化保留项。

## 2. 实现

新增 `DraftBoxView.continueEdit.test.ts`（jsdom，真挂载）：
- mock `@oa4rust/sdk` 的 `api.post` 对 `/draft/list/my/paging/` 返回 `{ data: rows, count }`，其余空；
- mock `@tanstack/vue-query` 的 `useQuery`（setup 即跑 queryFn，data/error/isLoading 为 ref）；
- mock `vue-router` 的 `useRouter` 返回 `push` 捕获器写进 `vi.hoisted` 的 `H.pushes`；
- 真挂载 `DraftBoxView`，`settle` 后用文本「继续编辑」定位按钮并 `click()`，断言 `H.pushes` 等于 `[{ path: '/approval/start', query: { draft: <真实 id> } }]`。

三个用例：
1. 单行 → `draft: 'd-7'`（真实 id）；
2. 双行 → 点第二行得 `draft: 'd-second'`，证明取被点击行的 id 而非固定值/首行；
3. 无 id 行 → 不跳转（`continueEdit` 的 `if (!id) return` 防御口径）。

R516 ④：删除源码判据行，改为覆盖者注释（跳转半支由新回归覆盖，回填半支仍由本支真挂载 StartProcessView 覆盖）。R516 仍 10 passed。

## 3. 注入证明（改坏 query 拼接 → 精确红 → 还原 SHA 一致）

把 `DraftBoxView.vue` 的 `query: { draft: id }` 临时改为 `query: { draft: 'wrong-id' }`：
```
DraftBoxView.continueEdit.test.ts:99  期望 draft 'd-7'，实际 'wrong-id'
DraftBoxView.continueEdit.test.ts:126 期望 draft 'd-second'，实际 'wrong-id'
Tests  2 failed | 1 passed (3)   EXIT=1
```
it③（无 id 不跳转）仍绿——证明红来自 query 拼接被改坏，不是测试脆弱。

还原后 `DraftBoxView.vue` SHA256 前后一致：
```
1F463F73072DF8E33BA8F314364F5BE3DEC680737A80B47F0C8B84F842206DBA
```

## 4. 格式无关证明（只改引号 → 旧 needle 红、行为断言绿）

把 `query: { draft: id }` 临时改为 `query: { 'draft': id }`（纯引号，JS 语义等价）：
- 旧 needle `void router.push({ path: '/approval/start', query: { draft: id } })` 的 `contains`：`True → False`（旧源码文本断言必红）；
- 新行为断言 `3 passed`，`FORMAT_TEST_EXIT=0`（不绑源码文本形态）。
- 还原后 SHA 回到 `1F463F73…`，一致。

## 5. 门禁（exit code）

| 命令 | 退出码 | 结果 |
|---|---|---|
| `npx vitest run R516.draftBox + DraftBoxView.continueEdit`（定向） | 0 | 2 files / 13 passed（10+3） |
| `pnpm typecheck`（7 workspace 项目） | 0 | 全包通过 |
| `npx vitest run`（全量） | 0 | 370 files / 2716 tests passed，28.31s |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0，.tmp-* 0 |

本次全量一次通过，无并发瞬态红。定向/全量输出里的 `Failed to resolve component: router-link`（StartProcessView 真挂载）与 `HTMLCanvasElement.getContext` 未实现均为 jsdom 既有告警，非断言失败。

## 6. 边界

- 只改上列三个文件；没有碰 `StartProcessView.vue` / `DraftBoxView.vue` 产品代码（两次注入均已还原，SHA 一致）。
- 未碰 `.local.keys`，未 git add/commit/push。
