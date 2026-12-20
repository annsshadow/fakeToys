# LoginScreen 登录失败可播报：模板 needle 改为容忍空白（t845）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 目标：`oa4rust/frontend/packages/ui/src/components/LoginScreen.errorAnnouncement.contract.test.ts`（46 行 / 3 个 it / 0 变异）。
- 断言行号：it1 :32-34（role=alert）、it2 :36-38（aria-live=assertive）、it3 :40-45（仍渲染 error 文本）。
- git status 无同文件冲突。按要求**未编辑 note 152/088/134**。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| ① role=alert | 模板接线；可容忍空白地断言 | 改为空白/属性无关的正则后保留 |
| ② aria-live=assertive | 同上 | 同上 |
| ③ 仍渲染 error 文本 | 可读同一 tag 后的插值 | 改为从同一 tag 后读 `{{ error }}` |

**未做真渲染**：要驱动 `error` 状态需要完整挂载 harness（Pinia + sdk 门面 + 登录失败流程，note 153 的 SSR+Vite `ssrLoadModule` 范式）；本轮没搭。三条断言都是同一个 DOM 元素的语义，保留并写理由。

## 2. 改动

- 新增 `const ERROR_TAG_RE = /<div\b[^>]*\bv-if=["']error["'][^>]*\bclass=["'][^"']*error-msg[^>]*>/i`，`errorTag()` 改用 `source.match(ERROR_TAG_RE)`（不再依赖属性的精确顺序与单空格）。
- it3 改为：同一 tag 必须含 `v-if="error"`，且紧跟在 tag 结束后的第一个表达式必须是 `{{ error }}`。

## 3. 格式无关证明

把视图里的 error div 改成多行属性：

```
旧 needle '<div v-if="error" class="error-msg"' 在源码中出现次数：0（旧断言必红）
新断言：Tests 3 passed（绿）
LoginScreen.vue SHA256 还原一致
```

## 4. 三组外部注入（每组注入后都字节还原，SHA256 一致）

| 注入 | 结果 |
|---|---|
| 删 ` role="alert"` | 1 failed \| 2 passed |
| 删 ` aria-live="assertive"` | 1 failed \| 2 passed |
| `>{{ error }}</div>` → `>登录失败</div>` | 1 failed \| 2 passed |

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（本文件） | 0（3 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
