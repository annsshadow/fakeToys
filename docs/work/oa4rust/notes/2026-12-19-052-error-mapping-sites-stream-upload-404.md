# 错误映射同类位点：stream / upload / 404（t524）

- 日期：2026-12-19
- 来源：`docs/work/oa4rust/notes/2026-12-19-051-sdk-403-message-preservation.md` §5（t523）
- 范围：`oa4rust/frontend/packages/core/src/{stream.ts, upload.ts, api.error-mapping.test.ts}`

## 1. 逐位点取证与判定

| 位点 | 改前代码 | 判定 | 依据 |
|---|---|---|---|
| `stream.ts:91` | `if (resp.status === 403) throw new PermissionError(FORBIDDEN_MESSAGE)` | **缺陷（过度覆盖）** | 下一行 `errorEnvelopeError` 本来就会读信封并保留 message；403 分支在读 body 之前就抛固定文案，无注释说明要脱敏 |
| `upload.ts:85`（`upload` multipart） | 同上一行形态 | **缺陷** | 同文件 `:86` 的 `errorEnvelopeError` 保留信封 message，403 是唯一例外 |
| `upload.ts:161`（XHR `uploadWithProgress`） | `settleReject(new PermissionError(FORBIDDEN_MESSAGE))` | **缺陷** | 紧接的非 2xx 分支（`:164-170`）就解析 `xhr.responseText` 的信封，说明 body 可用；403 却没读 |
| `upload.ts:238`（`uploadBytes`） | 同 `:85` 形态 | **缺陷** | 同文件 `:239` 的 `errorEnvelopeError` 保留信封 message |
| `httpStatusError` 的 404（`errors.ts`） | `if (status === 404) return new ApiError(NOT_FOUND_MESSAGE, 404)` | **有意保留（不改）** | 它只是 `errorEnvelopeError`（`transport.ts:45-56`）在**信封里没有 message**时的回退：`realMessage ? new ApiError(realMessage, …) : httpStatusError(…)`。服务端给了 404 原因时本来就会透传；固定文案是兜底，不是覆盖 |

## 2. 修复（统一口径：读信封 → 有可展示 message 用之 → 缺失/非法回退状态文案；错误类型与 status 不变）

- `stream.ts`：403 分支读一次 `resp.json()` → `extractErrorMessage(...) || FORBIDDEN_MESSAGE`，仍抛 `PermissionError`。
- `upload.ts`：新增本地 `forbiddenDetail(resp)`（同一口径），`upload` 与 `uploadBytes` 的 403 改用它。
- `upload.ts` XHR：403 分支解析 `xhr.responseText` 的信封，取不到再回退通用文案。
- 404：未改（见上表）。

## 3. 先红后绿

新增 3 条（`api.error-mapping.test.ts` 的 `403 保留服务端原因（t524：stream / upload / uploadBytes）`）：每个位点用带信封的 403 断言 message 透传、类型仍是 `PermissionError`、status 仍是 403。

注入反证（把 `uploadBytes` 的 403 分支回退成固定文案，随后按 SHA256 还原一致）：

```
× uploadBytes：信封 message 透传
Tests  1 failed | 19 passed (20)
AssertionError: expected '没有权限执行该操作' to be '附件不存在' // Object.is equality
```

GREEN：`Tests 20 passed (20)`（core 定向）。

**未完全覆盖的一处（如实记录）**：XHR（`uploadWithProgress`）的 403 已修但**还没有专门的单测**（`api.upload-progress.test.ts` 的 FakeXHR 可后续补），所以它的「先红后绿」在本单未完成。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm typecheck` | EXIT=0 |
| `pnpm exec vitest run frontend/packages/core frontend/packages/sdk` | EXIT=0（33 files / 206 tests） |
| `pnpm exec vitest run`（全量） | EXIT=0（357 files / 2663 tests） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
