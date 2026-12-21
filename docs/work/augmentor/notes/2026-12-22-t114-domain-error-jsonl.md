# t114 · CLI 加载器坏行改抛领域异常 DataFormatError

日期：2026-12-22 · 执行人：augmentor-dev · 范围：仅 `augmentor/`

## 问题依据

t90 在 `augmentor/cli/io.py` 的 `.jsonl` 分支里写了 `raise ValueError(f"...第 N 行...") from e`。
`tests/unit/test_exceptions.py::test_no_bare_builtin_raises_left_in_package` 的判据是「生产代码不得裸抛 ValueError/RuntimeError/TypeError/KeyError/Exception/AssertionError」⇒ 该用例 HEAD 态红，点名 `augmentor/cli/io.py:53 raise ValueError`。

## RED

新增 `tests/unit/test_cli_io_jsonl_domain_error_t114.py`：读一份第二行坏掉的 `.jsonl`，断言

- 抛的是 `DataFormatError`（领域异常，且仍是 `ValueError` 子类，向后兼容）；
- 消息里带**文件路径**与**行号**；
- 原始 `JSONDecodeError` 留在 `__cause__`（不吞原因）。

修前实跑：`1 failed, 4 passed`，失败点正是 `augmentor/cli/io.py:53: ValueError`。

## GREEN

`augmentor/cli/io.py`：

- `from ..exceptions import DataFormatError`；
- 坏行改为 `raise DataFormatError(f"{path} 第 {lineno} 行不是合法 JSON: {e}") from e`；
- docstring 的 Raises 改成 `DataFormatError`，并注明仍是 ValueError、原始原因在 `__cause__`。

验证：

- `python -m pytest tests/unit/test_cli_io_jsonl_domain_error_t114.py tests/unit/test_cli_io_jsonl_t90.py tests/unit/test_exceptions.py -q --no-cov` ⇒ **67 passed**。
- 受影响 CLI 套件（core/data_ops/merged/new/profiling/version/branch/preview-parity/pipeline + 两个 unit 分支文件 + 上述）= **273 passed**。
- 完整 `tests/unit`（440 文件分四块）：**9408 passed**；剩余红为非本批/已单列：`test_comment_refs_a184` 的 ambiguous 棘轮（467 vs 464）、`test_export_census_sentinel_l177` 语料规模（共享分支新增文件）、`test_parametrize_blind_face_l98` 的 5 个 `RulerNotProven`（该尺子要求整棵 tests 树被收集，分块跑不成立）。`test_exceptions` 已转绿。
- `ruff check augmentor/cli/io.py tests/unit/test_cli_io_jsonl_domain_error_t114.py` ⇒ 干净。

## 残留风险

- 消息仍带 `JSONDecodeError` 的原文（保留定位细节，未做本地化）。
- 只有 `.jsonl` 分支有这条上下文；`.json` 文件坏掉仍是 `json.load` 的原始 `JSONDecodeError`（它本身是 ValueError，不属裸内置 raise）。