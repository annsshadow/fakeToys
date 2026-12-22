# SDK 错误映射：403 通用文案覆盖服务端原因（t523）

- 日期：2026-12-19
- 来源：t521 mocked e2e 复核（M）。
- 范围：`oa4rust/frontend/packages/core/src/request.ts`、`api.error-mapping.test.ts`。

## 1. 取证：哪一层覆盖了 message

| 位置 | 代码 | 说明 |
|---|---|---|
| `packages/core/src/request.ts:88-90`（改前） | `if (resp.status === 403) { throw new PermissionError(FORBIDDEN_MESSAGE) }` | **在读取响应体之前**就抛出固定文案，服务端信封原文被丢弃 |
| `packages/core/src/transport.ts:45-56` | `errorEnvelopeError(status, statusText, resp)`：读 body → `extractErrorMessage(payload)` → 有 message 用它，否则回退状态文案 | 其它非 2xx 走这里，**保留**服务端原因 |
| `packages/core/src/errors.ts:13-17` | R138 注释 + `FORBIDDEN_MESSAGE = '没有权限执行该操作'` | 注释说的是「403/404 是业务结果，要给中文可读文案」，**没有**说要丢弃服务端原因 |
| `packages/core/src/errors.ts` BUG-B 注释 | 401 的两类语义分别用固定文案 | 401 才是明确的有意固定文案；403 没有同类说明 |

既有测试（`api.error-mapping.test.ts:129-134`、`:186-189`）都用 `emptyResponse(403)`，即「没有 body」的情形，并不要求「有 body 也覆盖」。

## 2. 判定：缺陷（过度覆盖），不是有意脱敏

依据：
1. 代码在拿到 body 之前就覆盖，不存在「读到但决定脱敏」的逻辑；
2. 其它状态码统一保留信封 message，403 是唯一例外且无注释/契约说明；
3. R138 的意图是让 403 更可读，而服务端 message 正是最可读、最可行动的那份；
4. 401 的固定文案有明确设计说明，403 没有。

## 3. 修复（最小）

`request.ts` 的 403 分支改为先读一次信封：
`extractErrorMessage(await resp.json()) || FORBIDDEN_MESSAGE`，仍抛 `PermissionError`（status 403 不变、错误类不变）。空 body / 非法 JSON 回退通用文案。

## 4. 先红后绿

新增用例（`api.error-mapping.test.ts` 的 `request() 403 文案（t523）`）：403 + `{type:'error', message:'work 已结束，不能退回'}` → 期望该原文；403 空 body → 期望通用文案。

RED（改前）：
```
AssertionError: expected '没有权限执行该操作' to be 'work 已结束，不能退回' // Object.is equality
```
GREEN（改后）：`Test Files 1 passed (1) / Tests 17 passed (17)`。

注入反证（把 403 分支还原成旧的一行，随后按 SHA256 还原一致）：
```
× 保留服务端错误信封的 message，缺失时回退通用文案
Tests  1 failed | 16 passed (17)
AssertionError: expected '没有权限执行该操作' to be 'work 已结束，不能退回'
```

## 5. 其它同类位点（未修，记录）

- `packages/core/src/stream.ts:91`、`packages/core/src/upload.ts:85/161/238`：同样直接 `PermissionError(FORBIDDEN_MESSAGE)`，未读信封。
- 404 走 `httpStatusError`（`errors.ts`）也是固定文案，同样丢弃服务端 message。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm typecheck` | EXIT=0 |
| `pnpm exec vitest run frontend/packages/core frontend/packages/sdk` | EXIT=0（33 files / 203 tests） |
| `pnpm exec vitest run`（全量） | EXIT=0（357 files / 2660 tests） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
