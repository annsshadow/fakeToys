# C10 core 拆分 U4：上传传输拆出 upload.ts（导出面零变化）

- 日期：2026-12-19（工作树取证时间）
- 任务：t464（C10 拆分续作，接 U1=t381、U2=t461、U3=t463）
- 范围：`oa4rust/frontend/packages/core/src/`（`api.ts` 修改、新 `upload.ts`）

## 1. U4 选型

候选：
- **upload / uploadWithProgress / uploadBytes**（本单选中）：三者共享同一套错误映射
  （401 刷新+重放、401 无刷新、403、错误信封、2xx 非法 JSON），只用到 `ApiClient` 的三件事
  （`resolveUrl` / `refreshSession` / `authenticationFailed`），是纯传输逻辑。
- `stream`（SSE + 空闲看门狗）：同样有这三项依赖，但还带流解析与看门狗状态，留作 U5。
- websocket 心跳：状态在 `OAWebSocketClient` 实例字段上，拆出要改结构（同 U3 的判断），不做。

## 2. 改动

新 `frontend/packages/core/src/upload.ts`（242 行）：

- `export interface TransportContext { resolveUrl; refreshSession; authenticationFailed }`
- `export async function upload<T>(ctx, path, formData, options?, retried = false)`
- `export function uploadWithProgress<T>(ctx, path, formData, onProgress?, options?)`
- `function uploadWithProgressOnce<T>(ctx, ...)`（XHR 真进度实现，模块私有）
- `export async function uploadBytes<T>(ctx, path, bytes, options?, retried = false)`

函数体逐字来自原方法，只做三类机械替换：
`this.resolveUrl|refreshSession|authenticationFailed` → `ctx.*`；
`this.upload<T>(` / `this.uploadBytes<T>(` / `this.uploadWithProgressOnce<T>(` → 带 `ctx` 的同名自由函数；
两格缩进 → 零缩进。

`api.ts`：
- 三段方法改为委托（一行调用）；
- 新增 **私有** `transportContext()` 适配器，把三项能力包成 `TransportContext`。
  没有把 `resolveUrl`/`refreshSession`/`authenticationFailed` 改成 public —— 那会扩大
  `ApiClient` 的公开 API，违反「导出面零变化」；
- `stream` 原样留在 api.ts（U5）。

类型依赖说明：`upload.ts` 里 `import type { ApiRequestOptions, ApiResponse } from './api'` 是
**type-only**，编译后消失，因此两模块之间没有运行时循环依赖。

行数：`api.ts` **566 → 413**；`upload.ts` 242 行。

## 3. 注入反证（行为未变）

把 `upload.ts` 里超时分支的文案改掉（`UPLOAD_TIMEOUT_MESSAGE` → `UPLOAD_FAILURE_MESSAGE`）：

```
 ❯ frontend/packages/core/src/api.upload-timeout.contract.test.ts (2 tests | 2 failed) 59ms
     × upload：timeoutMs 到期后报「上传超时」而不是「上传失败」
     × uploadBytes：timeoutMs 到期后报「上传超时」而不是「上传失败」
 Test Files  1 failed | 15 passed (16)
      Tests  2 failed | 119 passed (121)
```

还原后：

```
restored_sha256=1C137C2E33CF6E5E973D939DB8E5A9BBB36BFBA5B6A63106B3EC8171260FE5BA
matches_original=True
```

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm typecheck` | 0（全部 workspace Done） |
| `pnpm exec vitest run packages/core/src` | 0（16 files / 121 tests passed） |
| `pnpm test`（全量前端） | 0（354 files / 2647 tests passed） |
| `cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check` | 0（`unused_columns=65`，未变） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 未做 / 下一步

- `stream`（SSE + 空闲看门狗）留作 U5：同样用 `TransportContext` 即可拆。
- websocket 心跳/重连需要先决定是否接受结构性改动。
- `api.ts` 仍保留 `export * from './errors'`（U2 的兼容面）。
