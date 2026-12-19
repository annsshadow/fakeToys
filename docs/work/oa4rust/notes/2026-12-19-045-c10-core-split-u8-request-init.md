# C10 core 拆分 U8：request 的 header/body 组装纯函数化（行为不变）

- 日期：2026-12-19（工作树取证时间）
- 任务：t482（C10 拆分续作；U7 见 note 044）
- 范围：`oa4rust/frontend/packages/core/src/`（`request.ts` 修改、新 `requestInit.ts`、
  新 `requestInit.contract.test.ts`）

## 1. 耦合边界

`request.ts`（U7 后 114 行）里真正与「运行时」耦合的只有：

- `AbortController` + `bridgeAbort` + `armRequestTimeout`（取消/超时，U3/U7 已在 transport/requestPolicy）；
- `runtime.resolveUrl` / `runtime.refreshSession` / `runtime.authenticationFailed` / `runtime.isRefreshRequest`；
- `runtime.credentials` —— 它只是一个**值**（`RequestCredentials`），不是状态。

不耦合、可以纯函数化的是组装段：

```ts
const url = runtime.resolveUrl(path)
if (options?.params) { for (...) url.searchParams.set(k, v) }
const headers = { 'Content-Type': 'application/json', ...options?.headers }
const init: RequestInit = { method, headers, credentials: runtime.credentials }
if (options?.body !== null && options?.body !== undefined && method !== 'GET') {
  init.body = JSON.stringify(options.body)
}
```

本仓没有 token 拦截器（凭证走 cookie，`credentials: 'include'` 由 runtime 声明），所以没有别的隐藏依赖。

## 2. 改动

新 `requestInit.ts`（48 行）：

- `applyQueryParams(url, params?)`：`URLSearchParams.set` 逐个写入；
- `buildRequestInit(method, options, credentials)`：头默认值 + 覆盖、credentials、JSON body 分支。

`request.ts`（114 → 98 行）：

```ts
const url = runtime.resolveUrl(path)
// U8：查询参数写入与 init 组装是纯函数，在 requestInit.ts。
applyQueryParams(url, options?.params)
const init = buildRequestInit(method, options, runtime.credentials)
```

行为不变：头顺序（默认键在前、调用方同名键覆盖）、默认值与 `FormData/JSON` 分支逐字保留
（普通请求只有 JSON 分支；FormData 走 upload.ts，不受影响）。

导出面零变化：`requestInit.ts` 不经 `index.ts` 导出。

## 3. 注入反证（以及一次真实的覆盖缺口）

第一次注入：删掉 `&& method !== 'GET'` 守卫 →
**16 个测试文件全过（121 passed）**，没有任何用例变红。
原因：`api.test.ts` 只覆盖 PUT 的 JSON body，没有「GET 带 body」的用例。

于是给新纯函数补直接的契约测试 `requestInit.contract.test.ts`（5 条：GET 不带 body、POST/PUT 序列化、
null/undefined 不写、Content-Type 默认与覆盖 + credentials、applyQueryParams 写入/替换/缺省），
**同一注入再跑**：

```
 ❯ frontend/packages/core/src/requestInit.contract.test.ts (5 tests | 1 failed) 7ms
     × GET 不带 body，即使调用方传了
 Test Files  1 failed | 16 passed (17)
      Tests  1 failed | 125 passed (126)
```

另一个注入（`JSON.stringify(options.body)` → `String(options.body)`）由既有用例抓住：

```
 ❯ frontend/packages/core/src/api.test.ts (26 tests | 1 failed)
     × put() sends a JSON body and delete() sends none, on the correct verbs
```

两次还原后：

```
restored=True sha=437A446EC001C6D61F554CBE434FB820D1BD7833199206930614D82474FD957B
```

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm typecheck` | 0（全部 workspace Done） |
| `pnpm exec vitest run packages/core/src` | 0（17 files / 126 tests passed） |
| `pnpm test`（全量前端） | 0（356 files / 2655 tests passed） |
| `cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check` | 0（`unused_columns=65`，未变） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 未做 / 下一步

- `ApiClient` 自身的实例状态（`refreshPromise`、认证失败回调）仍是结构耦合点；
  再往下拆需要先把这些状态移进 holder，属结构性改动，需拍板。
- 本轮未动 websocket（`websocketLifecycle.ts` 已由 U6 拆出）。
