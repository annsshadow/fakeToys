# C10 core 拆分 U3：传输辅助拆出 transport.ts（导出面零变化）

- 日期：2026-12-19（工作树取证时间）
- 任务：t463（C10 拆分续作，接 U1=t381、U2=t461）
- 范围：`oa4rust/frontend/packages/core/src/`（`api.ts` 修改、新 `transport.ts`）

## 1. U3 选型

候选（t461 note §6）：
- **websocket 重连状态机**：`websocket.ts`（280 行）本身已独立成模块，重连状态
  （`reconnectAttempts` / `reconnectTimer` / `reconnectState`）是 `OAWebSocketClient` 的实例字段，
  拆出需要把这些字段搬进新的 holder 或把方法改成自由函数并传状态 —— 那是**改结构**，不是纯搬，
  与本轮「不动行为」的约束冲突，放弃。
- **api.ts 传输辅助**：`AbortBridge` / `bridgeAbort`（取消桥）、`errorEnvelopeError`（非 2xx 信封解码）、
  `parseJsonEnvelope`（2xx 非法 JSON 归一化）。三者是纯函数、只依赖错误族，与 `ApiClient` 状态无关
  ⇒ **选它**。

## 2. 改动

新 `frontend/packages/core/src/transport.ts`（70 行）：
`AbortBridge`、`bridgeAbort`、`errorEnvelopeError`、`parseJsonBody<T>`。

`api.ts`：
- 删除上述定义；
- `import { bridgeAbort, errorEnvelopeError, parseJsonBody } from './transport'`；
- 三处调用从 `parseJsonEnvelope<T>(resp)` 改为 `parseJsonBody<ApiResponse<T>>(resp)`
  （`parseJsonBody` 是纯泛型，**不 import api.ts 的 `ApiResponse`**，避免类型级循环依赖；行为完全一致：
  同样 `resp.json()`，失败同样 `throw new ApiError('malformed JSON response', resp.status)`）；
- **不 re-export**：这些符号本来就不是公开导出，`index.ts` 与 `@oa4rust/core` 的导出面零变化。

行数：`api.ts` **621 → 566**；`transport.ts` 新增 70 行。

## 3. 注入反证（行为未变）

把 `transport.ts` 里 `parseJsonBody` 的失败分支改成 `return {} as T`：

```
 ❯ frontend/packages/core/src/api.malformed-json.test.ts (3 tests | 3 failed) 45ms
     × request(): get() 把 2xx 非法 JSON 归一化为 ApiError 并保留 status
     × upload(): multipart 上传把 2xx 非法 JSON 归一化为 ApiError 并保留 status
     × uploadBytes(): 字节流上传把 2xx 非法 JSON 归一化为 ApiError 并保留 status
 Test Files  1 failed | 15 passed (16)
      Tests  3 failed | 118 passed (121)
```

还原后：

```
restored_sha256=B75787C334BA52BAA21FBA065575EE00529AD024D5C13A3A0ED06EF76DC11B6E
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

- websocket 重连状态机需要改结构（见 §1），留待单独评估。
- U4 候选：`ApiClient` 的 upload / uploadWithProgress（XHR）/ stream（空闲看门狗）三段；
  或 `websocket.ts` 的心跳/重连。
- `api.ts` 现有 `export * from './errors'`（U2 的兼容面）；`transport.ts` 不回导，公开面更干净。
