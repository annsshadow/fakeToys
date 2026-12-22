# loginLanding 契约判断（t867）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 目标：`packages/core/src/loginLanding.contract.test.ts`（73 行 / 9 断言 / 0 内存变异，node 环境）。
- 结论：**零改动**。大部分本来就是行为断言；其余是对 main.ts / LoginScreen / OAuthCallback 源码的接线断言，行为化需要各自整页挂载，成本高。

## 1. 逐条判断

| it | 行号 | 判断 | 处置 |
|---|---|---|---|
| 默认落地页是 /workbench/today（DEFAULT_LANDING） | :25-26 | 真值行为 | 保留 |
| main.ts 有 /workbench/today、无 /dashboard | :27-29 | main.ts 有副作用不可 import | 保留并写理由 |
| 已注册且非登录页目标原样保留 | :32-34 | 纯函数行为 | 保留 |
| 未知/已裁撤/登录页都回落默认 | :36-39 | 纯函数行为 | 保留 |
| 真实 memory router 下 catch-all 无路由名 | :41-53 | 真 router 行为 | 保留 |
| LoginScreen 先同源收敛再落地收敛、无 replace('/dashboard') | :55-60 | 源码接线；行为化需挂载 LoginScreen（本会话多次证实成本高） | 保留并写理由 |
| OAuth 回调不再硬编码 /dashboard、用 DEFAULT_LANDING | :62-66 | 同上（需挂载 OAuthCallback） | 保留并写理由 |
| 已登录用户经未知路径回登录时守卫送回工作台 | :68-72 | main.ts 守卫源码 | 保留并写理由 |

该文件没有内存变异元测试，因此没有可删项。

## 2. 注入与格式无关证明

无新增行为断言，也无已证冗余的断言可删，因此本轮没有注入对象；格式无关证明同样不适用（本轮未改任何断言）。

## 3. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（本文件） | 0 |
| `pnpm typecheck` | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
