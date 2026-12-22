# R563 账号管理登录账号：变异元测试删除（t828）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 指定行 #37：`apps/desktop/src/views/R563.loginAccountAdmin.contract.test.ts`（AccountManagementView.vue，208 行，L）。
- 断言行号：GUARDS ①-⑥ :67-102、①基线 :134-137、② :139-145、③ :146-169、④ :170-187、⑤反证 :188-194、⑥反证 :195-201、⑦反证 :202-208。
- git status 无同文件冲突。按要求**未编辑 note 088 / note 134**。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| ① 基线：六条守卫全部通过 | 守卫基线（守卫均为源码文本：数据源、锁定态、写端点、门面 URL、重置表单、状态列） | 保留（②③④ 依赖同一批守卫语义的运行时实证） |
| ② 运行时：列表走 auth_person、状态列读 locked | 真挂载行为 | 保留 |
| ③ 运行时：解锁/编辑/重置密码走 PUT /person/** | 真挂载行为 | 保留 |
| ④ 运行时：两次不一致与弱密码被拦、不发请求 | 真挂载行为 | 保留 |
| ⑤⑥⑦ 反证：内存变异后守卫必红 | 内存变异元测试 | **删除**，覆盖者 = **外部注入证明**（下） |

## 2. 外部注入证明（替代 ⑤⑥⑦）

把视图的 `orgPersonService.listLoginAccounts()` 改成 `listUsers()`：

```
Tests  7 failed (7)      INJECTED=1
（含基线 ①、运行时 ② 与三条反证）
视图 SHA256 还原一致，复跑 4 passed
```

## 3. 格式无关证明（成对）

只改空白：`orgPersonService.listLoginAccounts()` → `orgPersonService .listLoginAccounts()`：

```
Tests  4 failed | 3 passed (7)
（失败的 4 条 = 基线 ① + 三条反证；通过的 3 条 = 运行时 ②③④）
视图 SHA256 还原一致
```

⇒ 运行时断言不受源码格式影响，而守卫类断言会。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R563） | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
