# safeRedirect 契约判断（t848）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 152 S 清单里下一个未处理项 `packages/core/src/safeRedirect.contract.test.ts`（61 行 / 2 源码断言 / 0 变异；避开在途的 LoginScreen.performance、OrganizationSelector、R496）。
- 结论：**零改动**（三条已是行为断言，第四条需重型挂载 harness）。

## 1. 逐条判断

| it | 行号 | 判断 | 处置 |
|---|---|---|---|
| ① 外源目标回落 /dashboard | :28-41 | 纯函数行为（并用 WHATWG URL 验证 fixture 真的出源） | 保留 |
| ② 站内深链（含 query/fragment）原样 | :43-47 | 纯函数行为 | 保留 |
| ③ 数组/非字符串输入 | :49-54 | 纯函数行为 | 保留 |
| ④ LoginScreen 已接 resolveSafeRedirect、不再用旧 startsWith 守卫 | :56-60 | 源码文本；行为化需挂载 LoginScreen + router + 登录态（本会话多次证实该 harness 成本高） | **保留**并写理由 |

无内置变异元测试。

## 2. 注入与格式无关证明

无新增行为断言，故无注入对象。已有的三条纯函数用例本身对源码格式完全不敏感（它们不读源码）；④ 是唯一的文本断言，本轮未转换。

## 3. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（safeRedirect） | 0（4 passed） |
| `pnpm typecheck` | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
