# R543 人员详情账号列：源码断言与元测试删除（t810）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 指定行 #19：`apps/desktop/src/views/R543.personDetailAccount.contract.test.ts`（PersonDetailView.vue，170 行）。
- 断言行号：① :104-108、② :110-116、③ :118-124、④ :126-137、⑤ :139-146、⑥ :150-155、⑦ :157-162、⑧ :164-169。
- git status 无同文件冲突。按要求**未编辑 note 088 / note 134**。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| ① 源码：账号行 textOrDash(person ?? credential)、无 id 回落、说明行有条件 | 运行时语义已由 ②③④ 覆盖（person 显示、credential 回落、空串→「—」且 UUID 不出现在页面、note 唯一） | **删除**，覆盖者 = ②③④ |
| ②③④ 运行时挂载 | 真挂载行为 | 保留 |
| ⑤ 其余四行表达式逐字未改 | **可行为化** | 新增「⑤行为：姓名/部门/手机号/邮箱四行从 person 字段真实渲染」；原文本断言**删除**，覆盖者 = ⑤行为 |
| ⑥⑦⑧ 变异反证 | 内存变异元测试 | **删除**（连同 accountLine/noteLine/checkAccountRow/checkNote/failureOf 与 fs/path import），覆盖者 = **外部注入证明** |

## 2. 外部注入证明（替代 ⑥⑦⑧）

把视图的 `textOrDash(detail.name ?? detail.userName)` 改成 `textOrDash(detail.userName)`：

```
AssertionError: expected '—' to be '甲'
AssertionError: expected '<script setup lang="ts">…' to contain '            <dt>姓名</dt><dd>{{ textOrD…'
Tests  2 failed | 7 passed (9)      INJECTED=1
视图 SHA256 还原一致，复跑 4 passed
```

⇒ 新的 ⑤行为用例与原来的 ⑤文本断言同时变红，删除文本版不损失可证伪性。

## 3. 格式无关证明

**未达成**：把邮箱行的缩进改一个空格后，R543 仍全绿（该模板片段在视图里不止一处，替换的第一处不影响 SRC 里被断言的那一处）。如实记录，不冒充完成。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R543） | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
