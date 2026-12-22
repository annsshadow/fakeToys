# AttendanceApp.writeEnvelope：逐条判断（t739）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/AttendanceApp.writeEnvelope.contract.test.ts`
- 结论：**该族本来就是行为级，无需转换；零改动。**

## 1. 判断依据

文件头（:3）自述「源码级真执行，非文本断言」，实读确认：

| 部分 | 是什么 | 判断 |
|---|---|---|
| `readFileSync(AttendanceApp.vue)`（:10）+ `extractFn`（:12-45，大括号配对带字符串/转义处理）+ `stripTs`（:47-69） | **提取真实函数体的 harness** | 必要手段：要执行 `writeSucceeded`/`guardedWrite` 只能从真实源码取，不是断言 |
| `new Function(...)` 执行真实 `writeSucceeded` / `guardedWrite`（:71-78） | 执行真实实现 | 行为级 |
| 全部断言 | `calls.api` / `calls.toast` 等**执行结果**上的 `toMatch`（全文无 `toContain`，也没有 `expect(source)` / `expect(src)`） | 行为级：断言的是发出去的请求与提示，不是源码文本 |

## 2. 处置

- 源码文本断言：**0 条**，无需转换。
- mutate 元测试：无。
- 保留项理由：`extractFn` 的 `source.indexOf(sig)` 对函数签名敏感，但它只在签名被改时失败（那是真实重构，应同步本测试），不是格式敏感断言。

## 3. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0 |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
