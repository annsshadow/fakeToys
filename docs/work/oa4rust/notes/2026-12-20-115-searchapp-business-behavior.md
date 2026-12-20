# SearchApp.business：可行为化部分迁移（t799）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 134 第 6 行 `apps/desktop/src/views/SearchApp.business.contract.test.ts`（SearchApp.vue，S）。
- 断言行号：it1 :13-19、it2 :21-27、it3 :29-35、it4 :37-42。git status 无同文件冲突。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| it1 搜索面板/表单/结果区/分类 tab 四个 testid + 两条文案 | 部分可行为化：面板/表单/文案可；结果区与 tab 需要精确响应形状才能驱动 | 前半 **已转换**（behavior ①）；后半 **保留**并写理由 |
| it2 搜索框是 type=search 的真表单 + 提交按钮 + v-model | 可行为化 | **已转换**（behavior ②：输入后值被读回） |
| it3 tab 三分类 + role=tablist + v-for results | 依赖结果数据形状 | **保留**并写理由 |
| it4 不暴露 /api/、无 loadSearchTwin、无孪生端点 | 源码级负向 | **保留**并写理由 |

## 2. 新行为用例（SearchApp.business.behavior.test.ts，2 passed）

真挂载 `SearchApp.vue`（mock sdk 传输层、vue-query、vue-router）：
① `search-panel`/`search-form` 两个 testid 存在，「全局搜索」「跨查询设计与查询视图的统一检索」可见；
② `input[type=search]` 存在、`form button[type=submit]` 存在、写入后组件读回同一值（v-model）。

## 3. 注入证明

去掉搜索输入的 `type="search"`：

```
AssertionError: expected null not to be null
Tests  1 failed | 1 passed (2)      INJECTED=1
视图 SHA256 还原一致，复跑 2 passed
```

## 4. 格式无关证明（成对）

把 `data-testid="search-panel"` 改成单引号：

```
旧断言红：默认视图提供搜索面板、搜索表单与结果区业务区块
行为用例绿 → Tests 1 failed | 5 passed (6)
视图 SHA256 还原一致
```

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（SearchApp 两文件） | 0（5 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
