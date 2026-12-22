# C10 拆分收尾：sdk 三个测试对齐到 core（t398）

- 日期：2026-12-18
- 背景：t381（C10 core 拆分，`docs/work/oa4rust/notes/2026-12-19-012-c10-core-split-batch1.md`）把
  `api.ts` / `safeRedirect.ts` / `types.ts` / `websocket.ts` 从 `packages/sdk/src` 迁到
  `packages/core/src`，`sdk/src/core.ts` 变成 `export * from '@oa4rust/core'` 兼容层。
  三个测试仍指向旧位置/mock 旧模块。
- 边界：只改测试；未碰产品源码；未 git 写操作。

## 1. 失败根因（逐条取证）

| 测试 | 原文 | 根因 |
|---|---|---|
| `apps/desktop/src/views/R55.logViewer.contract.test.ts` | `Error: ENOENT: no such file or directory, open '...\packages\sdk\src\api.ts'` | `API_TS` 读旧路径；文件已迁到 `packages/core/src/api.ts` |
| `packages/sdk/src/auth.test.ts` | `Error: ENOENT: no such file or directory, open '...\packages\sdk\src\api.ts'` | `readSource('api.ts')` 相对 `sdk/src`；同上 |
| `packages/sdk/src/router.test.ts` | `TypeError: vi.mocked(...).mockResolvedValue is not a function` ×3 | `vi.mock('./api.js', ...)` 指向的模块已不存在；`router.ts:4` 现在 `import { api } from '@oa4rust/core'`，mock 没生效，`api.get` 是真实函数 |

## 2. 改动点（3 个文件，各一处）

1. `R55.logViewer.contract.test.ts`：`packages/sdk/src/api.ts` → `packages/core/src/api.ts`（断言语义不变）。
2. `packages/sdk/src/auth.test.ts`：`readSource('api.ts')` → `readSource('../../core/src/api.ts')`（仍断言 `credentials: 'include'`、无 Authorization/Bearer/getItem/setItem）。
3. `packages/sdk/src/router.test.ts`：`vi.mock('./api.js', …)` → `vi.mock('@oa4rust/core', …)`（mock 对准真实依赖模块；三个 checkAuth 用例的 mock 语义不变）。

## 3. RED → GREEN 原文

RED（逐个把修复行改回旧形态后跑，随后还原、SHA256 一致）：

```
### R55.logViewer.contract.test.ts
Error: ENOENT: no such file or directory, open '...\packages\sdk\src\api.ts'
### auth.test.ts
Tests  1 failed | 1 passed (2)
Error: ENOENT: no such file or directory, open '...\packages\sdk\src\api.ts'
### router.test.ts
Tests  3 failed | 7 passed (10)
TypeError: vi.mocked(...).mockResolvedValue is not a function
```

GREEN：

```
cd oa4rust && pnpm exec vitest run frontend/apps/desktop/src/views/R55.logViewer.contract.test.ts frontend/packages/sdk/src
 Test Files  16 passed (16)
      Tests  80 passed (80)         EXIT=0
```

## 4. 门禁与全量

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run`（全量） | **EXIT=0**：`Test Files 345 passed (345)` / `Tests 2624 passed (2624)` |
| `pnpm typecheck` | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

剩余红名单：**无**（全量 345 文件全绿；t397 负责的 R515/R516/R488/R496 组在本轮全量里也没有红）。
