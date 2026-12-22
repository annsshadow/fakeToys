# vitest 收集到 packages/sdk/dist 的过期编译测试（ENOENT dist/api.ts）（t662）

- 日期：2026-12-20
- 范围：`oa4rust/vitest.config.ts`；本地删除了 `frontend/packages/sdk/dist`（gitignored 的构建产物，不入库）

## 1. 取证

| 项 | 结果 |
|---|---|
| 复现 | `cd oa4rust/frontend && npx vitest run packages/sdk` → EXIT=1：`packages/sdk/dist/auth.test.js` 失败，`Error: ENOENT: no such file or directory, open '...\packages\sdk\dist\api.ts'`（46 files / 1 failed） |
| dist 是否被忽略 | 是：`git check-ignore -v` → `.gitignore:10:dist/`，不入库 |
| dist 从哪来 | 本地构建/手工 tsc 的旧产物（44 文件，含编译后的测试），不是本轮生成 |
| 为什么被收集 | 根 `oa4rust/vitest.config.ts` 的 `exclude` 只写了顶层 `'dist'`，没有 `**/dist/**`；包级 dist 因此仍会被收集 |
| 其它 dist | `frontend/dist` 78、`packages/apis/dist` 56、`packages/locales/dist` 4、`packages/ui/dist` 2（只有 sdk/dist 含编译测试，共 30 个测试文件分布在 dist 里） |

## 2. 修复

`oa4rust/vitest.config.ts`：

```diff
-    exclude: ['node_modules', 'dist', '**/node_modules/**', 'mobile/**', 'test-results/**'],
+    // t662：包级 dist 里的旧编译测试也会被收集（ENOENT dist/api.ts），排除任意层级的 dist。
+    exclude: ['node_modules', '**/dist/**', '**/node_modules/**', 'mobile/**', 'test-results/**'],
```

并删除本地过期产物 `frontend/packages/sdk/dist`（gitignored，未入库；没有为绕过而删任何源码测试）。

## 3. 验证

- 修复前：`npx vitest run packages/sdk`（frontend 下）→ 1 failed（原文见 §1）。
- 修复后：同命令 → **16 files / 78 tests passed**（EXIT=0）。
- 全量 `npx vitest run`（oa4rust 根）→ **358 files / 2672 tests passed**。
  计数说明：全量 include 是 `**/*.test.ts`，dist 里的编译测试是 `.js`，本来就不进全量集合，所以全量文件数与基线（358）一致；变化只在带路径过滤的 scoped 运行。

## 4. 注入反证（还原 SHA 一致）

临时把 exclude 改回 `'dist'`（其余不变），再跑 `npx vitest run packages/sdk`：

```
INJECTED exit = 1
❯ packages/sdk/dist/auth.test.js (2 tests | 1 failed)
✓ packages/sdk/src/auth.test.ts (2 tests)
Test Files  1 failed | 45 passed (46)
Tests  1 failed | 271 passed (272)
FAIL  packages/sdk/dist/auth.test.js > browser authentication regressions > keeps browser sessions cookie-only
Error: ENOENT: no such file or directory, open '...\packages\sdk\dist\api.ts'
```

`vitest.config.ts` 按 SHA256 还原一致。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm typecheck` | 0 |
| 全量 `npx vitest run` | 0（358 files / 2672 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
