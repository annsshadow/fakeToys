# 源码文本断言第三批：R80 contentReviewList 部分转行为断言

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t668（同 t663/t666 判据，见 note 083/084）
- 范围：`oa4rust/frontend/apps/desktop/src/views/R80.contentReviewList.contract.test.ts`

## 1. 逐条判断（6 个 it，共 10 处源码/行为断言）

| 条目 | 断言对象 | 能否行为化 | 处置 |
|---|---|---|---|
| ① 门面活调用 | 真实 `H.calls`（行为）**+** `domainFacades.ts` 源码文本 2 条 | 行为部分已在；源码 2 条可由活调用替代 | **删源码 2 条**，保留活调用（method/path/body/旧端点零命中） |
| ② 决定性 DOM | 真挂载 `ContentReviewView.vue` + mock 真列，断言行数/字段/published 排除/空态分流 | 本来就是行为断言 | 不动 |
| ③ 空数组才空态 | 真挂载 + 空信封 | 本来就是行为断言 | 不动 |
| ④ 三点实证与真注册 | 后端 `cms_assemble_control/src/lib.rs`、`shared_http/response.rs`、两份路由 fixture、View 源码 | **否**：断言的是后端源码与生成 fixture | 保留（理由写进本条注释口径不变） |
| ⑤ R15 守卫最小同步 | 另一个契约测试文件 `R15.contentReview.contract.test.ts` 的源码文本 | **否**：断言的是守卫文件本身 | 保留 |
| ⑥ 三点实证定性 | `ContentReviewView.vue` 与 `domainFacades.ts` 源码文本 | **是**：① 活调用 + ② 挂载 DOM 已覆盖同一事实 | **删除**（同义反复） |

结果：R80 从 6 个 it 变 5 个，全部通过。

## 2. 注入反证（改坏行为，不是格式）

把 `domainFacades.ts` 的 `listForReview` 端点改回旧的按 ids 端点
（`api.post('/document/list/document'`）：

```
 ❯ R80.contentReviewList.contract.test.ts (5 tests | 2 failed)
     × ①门面活调用：listForReview 精确命中新端点、空 body 合法；旧按 ids 端点零命中
     × ②决定性 DOM：真列真状态 mock，draft 待审行进 DOM、published 排除、四字段真值（旧实现必红）
AssertionError: 必须走全量列表端点: expected '/document/list/document' to be '/document/filter/list/1/size/50/manager'
```

还原后 `restored_sha256=A337BA11D8C554EDEF16C631572951F0048FBD2D9974D5203744001E99D95AAA matches_original=True`。

## 3. 格式无关证明（只改空白）

把门面模板里的 `${1}/size/${50}` 写成 `${ 1 }/size/${ 50 }`（取值完全相同，只是空白）：

```
mutated: whitespace-only change applied
old_needle_after=False      ← 被删掉的旧源码断言（contains 该 needle）此时必红
 Test Files  1 passed (1)    ← 行为断言仍绿
      Tests  5 passed (5)
```

文件已字节还原（SHA 同上）。

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm exec vitest run apps/desktop/src/views/R80.contentReviewList` | 0（5 tests） |
| `cd oa4rust && pnpm typecheck` | 0 |
| `cd oa4rust && pnpm test`（全量） | 0（360 files / 2679 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 限制

- 只做了 R80 一个族；note 083 §7 的其它族（R55/R516/R515/R91 等）仍待后续。
- ④⑤ 保留的源码断言本质上仍会受格式化影响，但它们断言的是后端源码与守卫文件，前端行为断言替代不了。
