# C10 U4（upload / uploadWithProgress / stream）：已在此前单元完成，本轮不重复

- 日期：2026-12-19
- 任务：t499（模板把 U4 写成「upload / uploadWithProgress / stream 三段」）
- 范围：`oa4rust/frontend/packages/core/src/`

## 1. 核对结论：已做完

| 段 | 现所在模块 | 证据 |
|---|---|---|
| `upload` / `uploadWithProgress` / `uploadBytes` | `core/src/upload.ts`（含 `TransportContext`） | 提交 `ee28e1f03`「C10 core 拆分 U4——上传三段移入 upload.ts，api.ts 566→413 行 (t464)」；note 039 |
| `stream` | `core/src/stream.ts` | 提交 `81a680bad`「C10 core 拆分 U5——stream 流式读取移入 stream.ts，api.ts 413→313 行 (t467)」；note 040 |

`api.ts` 现在只剩 `ApiClient` 与类型（252 行），上传/流式都已是薄委托。

因此本单没有可拆的东西，未改任何源码（也没有可做的注入反证：没有新代码）。

## 2. 门禁现状（本轮复核，全部通过）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm typecheck` | 0 |
| `pnpm exec vitest run packages/core/src` | 0（17 files / 126 tests） |
| `pnpm test`（全量前端） | 0（357 files / 2659 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 3. field_inventory：入口时的漂移与重钉

`python scripts/field_inventory_snapshot.py --check` 在本轮开始时报 **DRIFT（18 处，exit 1）**，
来源 `crates/processplatform_assemble_surface/src`。这不是本单造成的：它来自**已提交**的
`e7cc78454`（t491/t496：附件列表端点补会话/归属门，work/job/workcompleted/flag 都按 work 解析）
之后没有重新生成快照。

处置（只重生成、不改源码语义）：

```
$ python scripts/field_inventory_snapshot.py --write
field-inventory: wrote ...\field_inventory.snapshot.json (handlers=685, selects=539, serialized_keys=81, unparsed=174)
$ python scripts/field_inventory_snapshot.py --check
field-inventory: OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=65, unparsed=174)
$ ... --source crates/cms_assemble_control/src ... --check
field-inventory: OK (handlers=282, selects=166, serialized_keys=131, unbacked_keys=238, unused_columns=101, unparsed=497)
$ ... --source crates/mcp_server/src ... --check
field-inventory: OK (handlers=4, selects=0, serialized_keys=12, unbacked_keys=26, unused_columns=0, unparsed=16)
```

changed path：`oa4rust/backend/scripts/field_inventory.snapshot.json`（生成物）。

## 4. 限制

- 没有重新做 U4/U5 的拆分，也没有再造一份重复的注入反证；原两份 note（039/040）已含当时的 RED→GREEN 与 SHA 还原。
- 快照重钉只反映已提交代码的现状；若后续还有附件门相关提交，需要再次 `--write`。
