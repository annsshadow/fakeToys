# CLI 与 web API 行为一致性审计（T635）

- 日期：2026-12-19
- 范围：`augmentor/augmentor/cli` ↔ `augmentor/api/routes`。
- 方法：逐能力对照 parser 默认值与 API 请求模型默认值（模型默认由脚本从 `model_fields` 实推，不靠手抄），
  再看 CLI 命令体把参数怎么交给同一个 SDK。
- 判据：同一输入在两侧得到不同结果（默认值不同 / CLI 跳过校验 / 退出码与错误语义不一致）。

## 1. 对照表

| 能力 | API 默认 / 语义 | CLI 默认 / 语义 | 判定 | 证据 |
|---|---|---|---|---|
| search | `SearchRequest.fields=None` ⇒ SDK 默认 `["instruction","output","input"]` | `--field` 默认 **`["instruction","output"]`** | **真缺陷（已修）** | `augmentor/search_enhanced.py:390`；`cli/parser.py` 的 search 段 |
| search 其它 | limit 100 / offset 0 / contains / 0.6 / ngram 2 | limit None 但命令体显式 `100 if None`，其余同 | 一致 | `cli/commands/data_ops.py:173` |
| aggregate | `target_size: Optional[int] = None`，但有效默认 100（聚合器口径） | `--target-size` 默认 100 | 一致（有效语义） | `tests/integration/test_api_dataset_system_tools.py:1514` 钉住「省略回落 100」 |
| sample | random / size None / ratio None / seed None / stratify_key instruction | 同 | 一致 | 两侧定义 |
| split | 0.8 / 0.1 / 0.1 / seed None / stratify False / stratify_key instruction / shuffle True | 同（`--no-shuffle` 是反向旗标） | 一致 | 两侧定义 |
| merge | deduplicate True / 0.9 / preserve_order True / max_items None | 只有 `--no-dedup`（去重默认开），其余三只无旋钮 | 能力差，不是默认矛盾 | `cli/parser.py` merge 段 |
| convert | `target_format` 默认 `jsonl` | `--format` 必填 | 有意：CLI 不替用户选目标格式 | 两侧定义 |
| export | `formats=None` ⇒ 配置或全部格式（目录模式） | 单文件模式 `args.format or "json"`；目录模式必须 `--formats` | 两种能力面不同（单文件 vs 批量目录），不是同一输入 | `cli/commands/export.py:85` |
| preview | `format=None` ⇒ `config.export.default_format` | 默认 `jsonl` | 潜在差异，未确证（配置默认不是写死值时才分叉） | 两侧定义 |
| health-gate | 0.6 / 0.3 / 0.8 / weights None / text instruction / block_on_warning False | 同 | 一致 | 两侧定义 |
| backup / dependency 目录 | `data/.backups`、`data/.dependency_registry` | 同（L328 已对齐） | 一致 | `cli/parser.py` 的 L328 注释 |
| version | pipeline 的 `VersionManager`，`versioning.storage_dir` 默认 `data/versions` | `version_control.DatasetVersionManager`，`--versions-dir` 默认 `.versions` | **有意分层**：`version.py` docstring 写明合并后选「动作更全、依赖更少」的那套，两套 ID 规则/布局不同 | `cli/commands/version.py:12-33` |
| 错误语义 | HTTP 400/403/404/500 | 退出码 0/1（verdict_exit） | 入口惯例不同，不构成同一脚本的误判（脚本要么走 CLI 要么走 HTTP） | `cli/verdict.py` |

## 2. 真缺陷与修复：search 的默认字段被 CLI 私自收窄

- **机制**：不传 `--field` 时，API 走 SDK 默认（三条字段），CLI 只搜 instruction/output ⇒ 同一份数据、
  同一条 query，CLI 找不到 input 里的命中。
- **RED 原文**（新用例：query 只出现在 input 字段）：

```
>       assert len(items) == 1, "默认字段漏了 input：CLI 与 API/SDK 的默认不一致"
E       AssertionError: 默认字段漏了 input：CLI 与 API/SDK 的默认不一致
E       assert 0 == 1
```

- **修法（最小）**：`cli/parser.py` 的 `--field` 默认从 `["instruction","output"]` 改成 `None`，
  让 CLI 与 API 共用 SDK 的同一份默认（A77：一份权威）；命令体本来就原样透传 `args.field`。
- **GREEN**：`tests/integration/test_cli_dataset_tools.py -k SearchCommand` → **3 passed**。
- **注入反证**：把默认改回 `["instruction","output"]` ⇒ 同一支精确红（同上一段）；还原后
  `cli/parser.py` SHA256 前后一致：`35E389CD8B11FB49762E93E55015357C82E5A7239ECB2C15AC85E6C3EC6B9AE6`。

## 3. 门禁

- 定向：CLI search 3 passed；l224 42 passed。
- 全量 `python -m pytest -q`：**10999 passed / 2 skipped / 18 failed**，覆盖率
  **98.98%**（未达 99% 门槛）。
  18 条失败全是**并行成员在途改动**造成的计数/行号尺子漂移（工作树里 `augmentor/export.py`、
  `pipeline.py`、`streaming.py`、`test_export_atomic_l163.py` 正在被改，另有未跟踪的
  `test_export_stream_memory_t631.py`），涉及 a184/l79/l342/l177/l97/l98/l266/l259 与一条流式内存
  计时用例。与本任务的 parser 默认改动无可证关联（本轮只改 `parser.py` 一行默认与一支 CLI 测试）。
- `node scripts/check-docs-integrity.mjs`：EXIT=0（失效 0）。

## 4. 未做 / 边界

- 没有改 merge/convert/export/version 的能力差异（它们是产品面选择，已在表里给理由）。
- 没有碰后端路由或 SDK 语义；只让 CLI 回到 SDK 的默认。
- 未碰 `.local.keys`，未 git add/commit/push。
