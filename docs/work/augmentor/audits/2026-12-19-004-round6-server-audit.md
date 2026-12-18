# round6 服务端只读缺陷审计（并发 / 事务错误语义 / 查询边界 / 权限 / 资源上限）

- 日期：2026-12-18
- 任务：t390（只读审计；**不改产品代码/测试**）
- 目标：为下一轮找**可证伪**候选。已修过的 t13 / t26 / t56 / t357 / t366 / t375 不重复报；与并行任务 t385（aug-oc 负责）的文件不重叠。
- 对照范围：`augmentor/api/`（HTTP 面：routes / deps / middleware）、`augmentor/augmentor/`（SDK 面：export / search / version / language / validation）、`augmentor/tests/`（判据现状）。
- 方法：静态读证为主（逐 file:line 定位），对最硬候选另做一次仓外 TestClient 现量；每条结论都给「读数 + 判据」，不写「可能有」的空话。

---

## 1. 结论摘要（宁缺毋滥）

| 等级 | 候选 | 维度 | 可证伪判据 | 建议 |
|---|---|---|---|---|
| **S** | `/api/export/batch` 的 `datasets` 无数量上限 | 资源上限 | 一次请求送 N 个**合法小文件**路径（请求体几 KB），N=101/200 均回 `200 success=True`，无任何 400/413；对照 merge/aggregate 同尺寸请求回 400 | 下一轮实施，加 `MAX_BATCH_EXPORT_DATASETS=100` |
| **M** | translate 就地翻译（`output_file==input_file`）跨锁 RMW 丢更新 | 并发/竞态 | 同一目标文件并发一个 translate（长 LLM 窗口）+ 一个 update，update 的改动被 translate 的最终写覆盖 | 触发面窄（默认关 + 需显式同路径），需产品先拍是否支持就地语义 |
| 低（仅记录） | `export_batch` 部分成功后抛错，已落盘文件不回滚 | 事务错误语义 | 其中一个格式名非法 → 请求回 400，但先前格式的文件已在输出目录 | 权衡题，不建议单独立项 |

其余 6 条疑似点**逐条排除**（第 4 节），不进候选池。

---

## 2. 候选 A（S）：`/api/export/batch` 的 `datasets` 无数量上限

### 2.1 读数与证据

- 入口模型 `BatchExportRequest.datasets: Dict[str, str]`（`augmentor/api/routes/export.py:60-64`）：只有类型标注，**没有长度约束**。
- 处理器 `batch_export`（`augmentor/api/routes/export.py:111-139`）在线程内执行：
  ```
  for name, path in request.datasets.items():
      datasets[name] = load_items(path)          # export.py:120-121
  ```
  每个 `load_items(path)`（`augmentor/api/deps.py:893-905` → `read_items(require_file(...))`）把**整份文件读进内存**；N 个键 = N 份数据常驻，随后 `export_batch(datasets, ...)`（`augmentor/augmentor/export.py:351-412`）再并发写出 N×格式数 个文件。
- 请求体本身很小：`datasets` 的值只是路径字符串，200 个条目也就几 KB，远低于 `web.max_upload_bytes`（出厂 256 MiB，`api/deps.py:252-283`），**请求体尺寸闸（`api/middleware/upload_gate.py:132-149`、`api/main.py:100-103`）完全管不到这一维**。
- **同族已有上限、唯独这里漏了**：`dataset_tools.py:60-68` 的 A402 注释把「小请求体、大内存」讲得很清楚，并给出 `MAX_MERGE_INPUTS = 100` / `MAX_AGGREGATE_DATASETS = 100`，超限即 400（不截断）。判据测试在 `augmentor/tests/unit/test_request_and_receipt_bounds_l309.py`，覆盖 merge/aggregate 的 `inputs`/`datasets`；**export 的 `batch` 端点不在其 coverage 内**。
- 现量复核（仓外临时目录 + 自建 JSON 数据文件，经 `resolve_data_path` 白名单）：

  | 请求 | 响应 |
  |---|---|
  | `datasets` = 101 个合法路径，`formats=["json"]` | `200`、`success=True`、`len(results)=101` |
  | `datasets` = 200 个合法路径 | `200`、`success=True`、`len(results)=200` |
  | 对照：`/api/dataset/merge` 送 101 个 `inputs` | `400`（A402 上限） |

  ⇒ 放大系数 N 完全由客户端决定，无服务端天花板。

### 2.2 为什么是缺陷（可证伪，不是设计权衡）

- merge/aggregate 与 export/batch 是**同一类输入形态**（请求点名若干文件路径 → 服务端全量读入内存）。产品已对前两者判「无上限=缺陷」并加了 400 拒；对第三者不做同样处理，没有口径上的理由，只能解释为漏网。
- 「请求体大小闸」与「文件数量闸」是正交的两道：前者挡bites，后者挡 fan-out。这一处两道都不挡客户端可控的 N。
- 危害可复现且可度量：常驻内存 ≈ N × 单文件大小，落盘文件 ≈ N × 格式数；N 无上限 ⇒ 单请求即可把服务拖入 OOM / 磁盘打满。

### 2.3 修复方向（留给下一轮，不在本轮做）

- 在 `export.py` 加 `MAX_BATCH_EXPORT_DATASETS = 100`（与 A402 同值、同「出厂默认、请求面不可覆盖」口径），`run()` 开头 `len(request.datasets) > MAX` 即 `raise HTTPException(400, ...)`（**拒，不截断**，避免静默改变语义）。
- 单测追加一条：`datasets=101` → 400 且**未读任何文件**（把计数检查放在 `load_items` 循环之前）；`datasets=100` → 正常。

---

## 3. 候选 B（M，触发面窄）：translate 就地翻译跨锁 RMW 丢更新

### 3.1 读数与证据

- `translate_endpoint`（`augmentor/api/routes/language.py:164-219`）：
  - line 187 `path = resolve_data_path(request.input_file)`；
  - line 188-191 `output_path = resolve_data_path(request.output_file, for_write=True) if request.output_file else None` —— `output_file` 与 `input_file` 可以指向**同一路径**，无任何拒绝；
  - line 192 `items = await read_json_file(path)` —— **读在锁外**；
  - line 200-209 `translate_dataset(...)` —— 逐条调模型，是**长耗时窗口**；
  - line 212 `atomic_write_json(output_path, result["items"])` —— **写在锁外**，走的是 `atomic_write`，不经过 `path_lock` / `mutate_json_file` 那套串行化。
- 对照：update / delete / upload 等写路径经 `mutate_json_file`（持 `path_lock`），已被 t26 那族修复串行化；translate 这一支的落盘口没串进去。
- 竞态窗口：A 发起 `translate(input=X, output=X)`，读旧 `items` 后进入 LLM 长调用；此时 B 的 update 持锁完成「读旧 → 改一条 → 写回」；A 返回后用**翻译自旧快照的整份 `items`** 覆盖文件 ⇒ B 的改动丢失。读与写都不持锁，中间还隔一个不确定的模型延迟。

### 3.2 判为 M 而非 S 的理由（诚实标注触发面）

- 默认 `multilingual.enabled=false`（`language.py:182-186`），要先开配置；
- 必须显式给 `output_file` 且等于 `input_file` 才构成就地写，正常用法是另存新文件；
- 需要两个写请求并发命中同一文件。

三条叠加使实际触发面窄，且「就地翻译是否应被支持」本身是产品口径问题（若定义为不支持，直接拒同路径即可消除竞态）。因此**不直接实施**，上报由 captain 拍板：若支持就地语义，修复方向是把 translate 的读-改-写整段纳入与 update 同一把 `path_lock`（或显式拒绝 `output_file == input_file`，二选一）。

---

## 4. 逐条排除（不进候选池，附理由）

| 疑似点 | 定位 | 判定 | 理由 |
|---|---|---|---|
| `privacy.py` 坏 JSON → 500 | `api/routes/privacy.py:48-71` | **不成立** | `read_items` 对 `json.JSONDecodeError` 抛 `HTTPException(400)`，`privacy` 侧的 `except HTTPException: raise` 原样透传，不会落 500。 |
| `version_history(limit)` 无路由上限 | `api/routes/version.py:209-214` | **已覆盖** | SDK `get_history` 内 `require_count` 有界；路由层无需重复设限。 |
| `search` 的 `limit`/`offset` 可超限 | `search_enhanced.py:329,382-383,427` | **已覆盖** | `require_count("limit"/"offset")` 拦负数/非法值，`paginated_indices` 切片受结果集本身约束；另有 `SEARCH_TIMEOUT_SECONDS=5.0`（`dataset_tools.py:68`）请求级超时。 |
| `token_ledger` 并发丢账 | `api/token_ledger.py:64,73-81` | **已修** | `record`/`snapshot` 三处 `+=` 均在 `self._lock` 内。`delta(before, snapshot())` 跨调用窗口会把并发 translate 的 token 算进本次回执——这是**估算口径**问题（多算不丢），非资源/正确性缺陷，且与 t375 已审账本面同族，不重复报。 |
| `export_batch` 部分失败静默 | `augmentor/export.py:399-412` | **已修** | `futures` 收集全部异常，`failures` 非空即 `raise failures[0]`（A340/L311），无「全失败仍回 200 空结果」的静默路径。 |
| `preview(size)` 无上界 | `augmentor/augmentor/preview.py:69-78,144-172` | **无害** | `require_count("preview_size", size)` 有下界；`items[:size]` 只是切片，上界再大也只是返回全量，`PREVIEW_CACHE_MAX=32` 已限缓存。 |
| 只读端点不挂 `verify_api_key` | `export.py:147/177`、`version.py:181/209`、`quality.py:286`、`audit.py:28`、`vector.py:81`、`language.py:136` | **有意分层** | 写端点挂、只读分析端点不挂，是产品既有分层（见 t353/t385 同类判据）；不是权限缺陷。 |

---

## 5. 事务错误语义补充观察（低，仅记录）

`export_batch`（`augmentor/augmentor/export.py:351-412`）用线程池并发导出，`failures[0]` 一旦非空就抛错，但**此前已成功写出的文件不会回滚**——调用方收到 400 的同时输出目录里已有部分产物。这与「整批原子」的语义预期可能不符，但导出本质是文件生成、部分产物常有复用价值，属权衡题，**不建议单独立项**；若未来要动，应先把「导出是否承诺原子」写成产品口径再谈实现。

---

## 6. 边界与未做

- 只读：未改任何产品代码或测试文件；本报告的落地文件是唯一改动。
- 未碰并行任务 t385（aug-oc）负责的文件。
- 未读 / 未写 `.local.keys` 或任何密钥。
- 未 git add / commit / push。
- 候选 A 的现量用的是**仓外临时目录**与自建的小 JSON 文件，未写入仓库数据树、未留临时文件于工作区。

## 7. 验证

```
node scripts/check-docs-integrity.mjs
```

（本文件落在 `docs/work/augmentor/audits/` 既有文档树；命令结果见任务回执。）
