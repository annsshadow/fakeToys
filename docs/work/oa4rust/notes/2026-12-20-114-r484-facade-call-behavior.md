# R484 通讯录新增人员：门面源码断言转真调用（t798）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 134 第 5 行 `apps/desktop/src/views/R484.orgPersonCreate.contract.test.ts`（OrgDirectoryView.vue, domainFacades.ts，S）。第 1–4 行已收口或在途，已避开。
- 断言行号：it1 :14-17、it2 :19-25。git status 无同文件冲突。

## 1. 逐条判断

| 断言 | 判断 | 处置 |
|---|---|---|
| it1 `typeof orgPersonService.createPerson === 'function'` | 真 import，已是行为 | 保留 |
| it1 `facade` 文本含 `api.post('/organization/assemble/control/person', body)` | **可行为化**：真调用门面并看请求 | **已转换**：mock `@oa4rust/sdk` 记录调用，`await orgPersonService.createPerson({name,unitId})` 后断言 `[{path:'/organization/assemble/control/person', body}]` |
| it2 视图含入口/表单 testid、`createPerson(`、`unitId: selectedUnitId.value`、不直连 api | 需整页挂载 `OrgDirectoryView` | **保留并写理由**（本轮不做 harness） |

## 2. 注入证明

把门面的端点改成 `/organization/assemble/control/person-injected`：

```
AssertionError: expected [ { …(2) } ] to deeply equal [ { …(2) } ]
Tests  1 failed | 1 passed (2)
门面 SHA256 还原一致，复跑 2 passed
```

## 3. 格式无关证明（成对）

只把门面的 `'...person'` 引号改成双引号：

```
新断言（真调用）：Tests 全过      NEW=0
旧断言（HEAD 版 R484）：AssertionError: expected '...' to contain 'api.post(\'/organization/assemble/con…'
Tests  1 failed | 1 passed (2)     OLD=1
门面 SHA256 还原一致
```

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R484） | 0（2 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
