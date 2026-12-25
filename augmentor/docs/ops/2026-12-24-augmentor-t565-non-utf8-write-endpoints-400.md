# t565 台账：非 UTF-8 文件写端点 500 → 400 统一

## 问题依据

t559 真实浏览器/HTTP 巡检发现：GBK 语料经 GET 读取/分析/预览/导出批次已按 t548 返回 400「数据文件不是 UTF-8 编码（第 N 字节起无法解码）」，但 4 个写端点仍回 500：

| 端点 | 触发链 |
| --- | --- |
| `POST /api/data/export` | `pipeline.export_dataset` → `_iter_export_items` → `open(..., encoding='utf-8')` 抛 `UnicodeDecodeError`，经 `raise_boundary_error` 落 500 |
| `POST /api/dataset/convert`（target jsonl / xlsx） | `converter._read_file` / `_read_stream` 抛 `UnicodeDecodeError`，经 `to_http_error` 落 500 |
| `POST /api/dataset/merge` | `dataset_ops.merge_files` 读侧抛 `UnicodeDecodeError`，经 `to_http_error` 落 500 |

根因：`UnicodeDecodeError` 不在 `CLIENT_FAULT_TYPES` 内，且 `to_http_error`（400 档）与 `raise_boundary_error`（400 档）均没有对应的客户端编码窄口，掉入 500 兜底（原文不进响应体，仅服务端日志）。

## 参考依据与方案选择

- t548 已确立同款判决文案与「只回字节偏移、不转发解码器英文原文」纪律；`api/deps.py` 中 `_json_decode_detail` 是同款模式。
- 先执行 G2 禁区核查：t30/t37 的 14 文件 SHA-256 禁区是前端测试文件集合，不含 `api/deps.py` ⇒ 选方案 A（在 `api/deps.py` 两个 400 档加窄口），不改读侧链路、不触碰禁区。
- 变动以最小行数和既有行号零平移为约束：新判定插在两处既有 400 档之后，共用 helper 置于文件末尾，保住 `def to_http_error(` 及 t370 账本引用的 `:587-589` 零平移。

## 改动内容

1. `augmentor/api/deps.py`（+15 / -0）：
   - `to_http_error`：`is_rejected_path_name` 之后新增 `isinstance(exc, UnicodeDecodeError)` → `HTTPException(status_code=400, detail=_unicode_decode_detail(exc))`。
   - `raise_boundary_error`：`JSONDecodeError` 支之后新增同款 `UnicodeDecodeError` 400 窄口。
   - 文件尾新增 `_unicode_decode_detail(exc)`，返回 `f"数据文件不是 UTF-8 编码（第 {exc.start} 字节起无法解码）"`。
   - 两处均保留 500 档固定文案兜底，未放宽其他异常类型。
2. `augmentor/tests/integration/test_non_utf8_export_convert_merge_t565.py`（新增，7 支、零 parametrize）：GBK/UTF-16 语料覆盖 4 端点 400 + 固定文案、合法 UTF-8 4 端点 200 不回归、门口窄性（UnicodeDecodeError→400；ValueError/TypeError/RuntimeError→500 固定文案）。

## 验证方式与实际结果

- **RED（改前）**：新守卫 6 failed / 1 passed；失败断言均为 `500 != 400`（仅合法 UTF-8 回归支通过）。与 t559 真实 HTTP 探针 4 端点 500 一致。
- **GREEN（改后）**：新守卫 + `test_data_encoding_l548.py` + `test_http_exception_passthrough_l265.py` + `test_boundary_narrowing_l314.py` + `test_client_fault_tier_l316.py` + `test_error_routing_roster_l315.py` + `test_doc_line_refs_l79.py` + `test_line_ref_content_audit_l342.py` = **135 passed / 0 failed**（EXIT 0）。
- **分支覆盖**：`api/deps.py` 新支弧 `[595,597] [595,599] [1020,1022] [1020,1023]` 双向覆盖；`def to_http_error(` 仍在 :525，t370 账本 `:587-589` 未平移。
- **回归**：export/convert/merge/dataset 相关 19 只套件 **726 passed / 0 failed**；安全与端点消费守卫 **133 passed / 0 failed**。
- **a184 定量反证**：`test_comment_refs_a184.py` 单文件现量 6 failed / 21 passed；用干净 HEAD（`git checkout HEAD -- api/deps.py` + 临时移走新测试文件）复测为同样 6 failed / 21 passed（dead_path 指向 t466 的 ExportDialog.tsx、dead_line 指向 t548 文档 pipeline.py:1019、ambiguous 477≠475、runtime_ns、scratch_pair、injection arm）；含本台账后单文件复测仍 6 failed / 21 passed；与 auq2/converter/export 合并批次 359 passed ⇒ 本轮**零新增** a184 红格。

## 遗留风险

- `test_export_census_*_l177.py::test_scanned_corpus_scale` 的既有语料规模红线（HEAD 526≠521，本轮后 527≠521）属既有债务，未在本轮范围内修改。
- a184 的 6 项既有红格未在本轮修复，需由对应债务任务处理。
