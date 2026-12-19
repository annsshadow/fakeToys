# mocked e2e：内容中心「新建文档」写操作闭环（t530）

- 日期：2026-12-19
- 新增：`oa4rust/e2e-mocked/content.write.spec.ts`（2 条：create-ok / create-fail）
- 运行：`cd oa4rust && pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/content.write.spec.ts`

## 1. 取证：端点与响应形状（file:line）

| 端点 | 调用点 | 形状 |
|---|---|---|
| `GET /document/list/mine`（带 page/size/keyword/status query） | `domainFacades.ts:291`；视图 `ContentDocumentsView.vue:20-39` | `data` 数组 + 信封 `count`（分页 total 用 count，不用本地长度） |
| `GET /cms/core/entity/column/list` | `domainFacades.ts:285`；视图 `:42-53` | `data` 数组 `[{id,name}]`，栏目下拉 |
| `GET /document/{id}` | `:300`；视图 `:57-66`（详情抽屉/编辑回填） | 信封，`data.data` 才是文档 |
| **`POST /document`（写）** | `:301`；视图 `confirmWrite :219-232` | body `{title, categoryId, content}`；成功 `writeNotice`「文档已新建（id）」；失败 `writeError` = `writeFailure`（保留服务端原文） |

## 2. mocked 内容

`who`（admin 角色）+ `list/mine` `{data:[],count:0}` + `column/list` `[{id:'col-1',name:'新闻栏目'}]` + `POST /document`（300ms 延迟，成功或 400 `{message:'标题重复'}`）+ catch-all。

## 3. 两条流程

`create-ok` / `create-fail`：
- 点「新建文档」→ 编辑器 → 填标题、选栏目、填正文 → 点「创建文档」；
- 断言二次确认前**零请求**；点「确认执行」后**在途按钮禁用**；
- `expect.poll` 到恰好一次 `POST /document`，body `matchObject({title:'E2E 文档', categoryId:'col-1', content:'E2E 正文'})`；
- 成功：`content-write-notice` 含「文档已新建」；失败：`content-write-error` 含「标题重复」；
- 结束后入口按钮恢复可点。

## 4. 真实缺陷

**无**。`ContentDocumentsView` 的写路径本来就有 `busyKey`（`:154`、`:214-215`、`finally :264-266`）、`ConfirmDialog :busy="!!busyKey"`（`:374-383`）与服务端原文回显（`writeFailure :200-208`）。本单只补 mocked e2e 覆盖，不改产品代码。

## 5. 注入反证（还原 SHA 一致）

去掉 `busyKey` 守卫与编辑器提交按钮的 `:disabled`（随后按 SHA256 还原一致）：

```
Error: 写请求在途时按钮必须禁用
expect(locator).toBeDisabled() failed
> 124 |     await expect(save, '写请求在途时按钮必须禁用').toBeDisabled()
2 failed
```

GREEN：`2 passed (6.2s)`。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/content.write.spec.ts` | EXIT=0（2 passed） |
| `pnpm typecheck` | EXIT=0 |
| `pnpm exec vitest run`（全量） | EXIT=0（357 files / 2664 tests） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
