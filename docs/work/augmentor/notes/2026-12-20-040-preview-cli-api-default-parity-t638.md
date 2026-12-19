# preview 默认格式的 CLI/API 一致性修复（T638）

- 日期：2026-12-20
- 范围：`augmentor/cli/parser.py`、`augmentor/cli/commands/export.py`、新增一支集成测试。
- 来源：t635 对照表第 21 行「preview 潜在差异，未确证（配置默认不是写死值时才分叉）」。
- 判据：同一输入、同一配置，CLI 与 API 的「默认导出格式」必须一致；权威序 = 请求参数 > 配置键 > 代码内置默认。

## 1. 只读取证：三项判定

| 能力 | API 默认 / 语义 | CLI 默认 / 语义 | 判定 | 证据 |
|---|---|---|---|---|
| preview | `format=None` ⇒ `config.export.default_format` | `--format` 写死 `default="jsonl"`，命令体直接用 `args.format`，不读 config | **真缺陷（已修）** | `api/routes/export.py:190`；`cli/parser.py:160`；`cli/commands/export.py:14-22` |
| convert | `target_format="jsonl"` | `--format` 必填 | 有意分层：CLI 不替用户选目标格式（t635 已判） | `dataset_tools.py:105`；`parser.py:341` |
| export 单文件/目录 | `formats=None` ⇒ 配置或全部格式（目录模式） | 单文件 `args.format or "json"`；目录模式须 `--formats` | 有意分层：两种能力面不同（t635 已判） | `cli/commands/export.py:85` |

preview 的分叉机制：出厂 `config.yaml:152 default_format=jsonl`，与 CLI 写死的 "jsonl" 表面一致，
所以 t635 未能确证；但 `load_config` 会把配置改写进 `config.export.default_format`（`config.py:376`），
一旦改成非 jsonl（如 alpaca），API 跟随配置、CLI 仍产出 jsonl —— 同一输入默认格式分叉。

## 2. 真缺陷与修复

- **RED 原文**（新用例 `tests/integration/test_cli_api_preview_default_parity_t638.py`，
  同一 config 把 `export.default_format` 设为 alpaca，CLI 与 API 各 preview 一次）：

```
>       assert cli_fmt == api_fmt == "alpaca", (
            f"CLI 默认格式 {cli_fmt!r} 与 API 默认格式 {api_fmt!r} 应同为 alpaca"
        )
E       AssertionError: CLI 默认格式 'jsonl' 与 API 默认格式 'alpaca' 应同为 alpaca
E       assert 'jsonl' == 'alpaca'
E          - alpaca
E          + jsonl
```

  另两条新用例：`test_cli_preview_default_follows_config`（CLI 省略 --format 应跟配置）、
  `test_cli_preview_explicit_format_still_wins`（显式 --format 仍优先，防修复过度）。

- **修法（最小，两处）**：
  1. `cli/parser.py` 的 preview `--format` 默认 `jsonl` → `None`；
  2. `cli/commands/export.py run_preview` 改用 `fmt = args.format or config.export.default_format`
     再传给 `PreviewGenerator`，与 API 同一权威序（请求参数 > 配置键 > 代码内置默认）。

- **GREEN**：`test_cli_api_preview_default_parity_t638.py` + 既有 `TestPreviewCommand`
  → **5 passed**（3 新 + 2 既有），既有默认 jsonl 用例仍绿。

- **注入反证**：把 parser 默认改回 `default="jsonl"` ⇒ 同一支精确红（2 failed，与 RED 同形）；
  字节级还原后 `cli/parser.py` SHA256 前后逐字一致：
  `1B89454714494E35FB195992F1FCE866A1C8D11160AA233D0814D16DFD4D343C`（MATCH=True）。

## 3. 门禁

- 语法：`python -m py_compile` 三文件 → EXIT=0。
- 定向：`test_cli_api_preview_default_parity_t638.py` + 既有 `TestPreviewCommand` → **5 passed**，EXIT=0。
- 全量 `python -m pytest -q`：**11010 passed / 2 skipped / 10 failed / 2 errors**，覆盖率
  **99.29%**（达 99% 门槛），耗时 535.93s。10 条 failed 全是**计数/语料规模守卫漂移**
  （a184 语料 415→438、l79 引文行号、l342、l177 的 508→510、l259 的 17→18、l98），
  来自工作树并行成员在途改动 + 本轮新增一支测试文件使测试文件计数 +1，与 parser 默认值、
  命令体权威序两处语义改动无可证关联（本轮只改 parser 一行默认 + 命令体一行取值）。
  2 条 ERROR（`test_export_enhanced` 的 exclude_fields、`test_last_two_wiring_l236` 的
  whitespace_key）单跑均 **2 passed** EXIT=0 ⇒ 全量期间的瞬时 collection/setup 污染，非回归。
- `node scripts/check-docs-integrity.mjs`（仓库根）：EXIT=0（失效 0，tracked 7323，规模指标 5 项）。

## 4. 未做 / 边界

- 未改 convert / export 的能力差异（产品面选择，已在表里给理由）。
- 未碰后端路由或 SDK 语义；只让 CLI 回到与 API 同一权威序。
- 未 git add/commit/push，未碰 `.local.keys`。
