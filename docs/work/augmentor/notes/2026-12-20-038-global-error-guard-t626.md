# 2026-12-20-038 全局未处理异常 / 异步 rejection 兜底（t626）

## 结论

补上入口级全局错误兜底：此前 `main.tsx` 既无 `window 'unhandledrejection'` 也无 `'error'`
监听，任何漏出业务层 catch 的 Promise rejection / 同步异常都会**静默消失** —— 用户点了没反应、
界面停在旧状态、控制台无痕。t621 的 `RouteErrorBoundary` 只接渲染期同步错误，接不住异步期；
本任务补的是异步期这道最后防线，与 ErrorBoundary 分工明确、不重复。

## 只读取证

- `augmentor/web/src/main.tsx`（原始 17 行）：只 `ConfigProvider + App`，无任何全局错误监听。
- 全仓 `src/` grep `unhandledrejection` / `window.onerror` / `addEventListener('error')` = 0 命中。
- 抽样业务层 catch 完备：`Dashboard.tsx:23-51`（loadVersions/healthCheck/getConfig/getModels 全带
  `.catch`）、`Export.tsx:61-68`（导出格式/数据集列表带 `.catch`）、`System.tsx:1115` 的 async
  `onClick` 有 try/catch/finally。即业务层并非普遍漏 catch —— 兜底定位是**最后一道防线**，
  覆盖未来新增代码、第三方库回调、以及边缘 Promise 链，而非修某个具体静默点。
- 与 t589 的关系：t589 审计 164 个 async 定义，无 catch 者都在 service 层（由调用方接）或 task
  回调内已 catch，故当时判「全局兜底缺失但无实际静默后果，按宁缺毋滥不硬修」。t626 的判据把
  「无全局兜底」本身列为缺陷（静默失败不可观测），属产品口径拍板，与本任务一致。

## 改动（仅 augmentor/web）

### 新增 `src/globalErrorGuard.ts`
- `installGlobalErrorGuard(options?): () => void`：注册 `unhandledrejection` + `error` 两个监听，
  返回 uninstall（幂等、测试间不污染）。
- `ErrorGuardOptions`：`notify`（默认 antd `message.error`）、`log`（默认 `console.error` 保留
  原始 Error 对象与堆栈）、`now`（默认 `Date.now`）、`dedupeMs`（默认 3000）。
- 时间窗去重：同 `kind:reasonText` 在窗口内只提示一次，避免轮询/连点刷屏；窗口外可再次提示。
- `reasonText` 对 Error/String/其它分别取 message / 原串 / JSON，失败再回退 `String()`。
- 零新依赖，只用已在依赖树的 antd。

### 改 `src/main.tsx`
- 在 `createRoot(...).render(...)` 之前调用 `installGlobalErrorGuard()` —— 先于任何业务代码注册，
  接住模块初始化阶段的失败；UI 提示统一走 antd message。

### 新增 `src/T626.globalErrorGuard.test.tsx`（5 条可证伪断言）
1. ① `unhandledrejection` → 用户可见提示一次 + 控制台保留原始 Error 对象。
2. ② 同一错误时间窗内去重（不刷屏）。
3. ③ 时间窗外同一错误可再次提示（窗口可恢复）。
4. ④ `error` 事件（同步异常冒泡到 window）同样兜住。
5. ⑤ uninstall 后不再拦截（可测试、不污染其它用例）。

## RED → GREEN 原文

**RED（模块不存在，精确变红）**：
```
FAIL  src/T626.globalErrorGuard.test.tsx [ src/T626.globalErrorGuard.test.tsx ]
Error: Failed to resolve import "./globalErrorGuard" from "src/T626.globalErrorGuard.test.tsx".
  Plugin: vite:import-analysis
Test Files  1 failed (1)
[exit code: 1]
```

**GREEN（`pnpm exec vitest run src/T626.globalErrorGuard.test.tsx`）**：
```
 ✓ src/T626.globalErrorGuard.test.tsx (5 tests) 8ms
 Test Files  1 passed (1)      Tests  5 passed (5)
```

中途 typecheck 曾报 `Mock<Procedure>` 不可赋给 `(text: string) => void`（TS2322），给 `vi.fn`
补显式泛型签名后消除，非业务逻辑问题。

## 注入反证

去掉 `globalErrorGuard.ts` 的去重守卫（`if (key === lastKey && at - lastAt < dedupeMs) return`），
测试②精确变红、其余 4 条仍绿：

```
❯ T626 全局错误兜底 (5)
  ✓ ① ...   ✓ ③ ...   ✓ ④ ...   ✓ ⑤ ...
  × ② 同一错误在时间窗内去重（不刷屏）
AssertionError: expected "vi.fn()" to be called 1 times, but got 2 times
 ❯ src/T626.globalErrorGuard.test.tsx:66:20
 Tests  1 failed | 4 passed (5)
```

字节级还原后三文件 SHA256 与注入前逐字一致：

| 文件 | SHA256 | 还原一致 |
| --- | --- | --- |
| `src/globalErrorGuard.ts` | `35A7FFF241A01DEF9B827B1E7ADF282BF2FE276E5F664D945C480B4DAD182B47` | True |
| `src/T626.globalErrorGuard.test.tsx` | `2AF046A0114376C9ABD97E82809057DE140609376EA880BCC6BBD7B185C88292` | True |
| `src/main.tsx` | `C565E99835C1F5DF1AEB3B4A39551A20D6B9690079EC4C2037983229B1AA92FF` | True |

## 门禁（全 EXIT=0）

| 命令 | 结果 |
| --- | --- |
| `pnpm typecheck` | EXIT=0 |
| `pnpm lint` | EXIT=0 |
| `pnpm format:check` | EXIT=0（All matched files use Prettier code style） |
| `pnpm test`（全量） | EXIT=0，57 files / 580 tests passed |
| `pnpm build:check` | EXIT=0（dist-check 体检通过，11 页 chunk 齐全） |

## 范围与边界

- 只改 `augmentor/web` 入口与新增两个 src 文件 + 本文档；未碰 product 后端、未碰 `.local.keys`、
  未 git add/commit/push、未引入新依赖。
- 不重复 t589（业务层 catch 可见性）、t621（渲染期 ErrorBoundary）：本任务是异步期全局兜底。
