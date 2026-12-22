# t122 · augmentor 剩余基线红收口（a184 / l177，l98 说明）

日期：2026-12-22 · 执行人：augmentor-dev · 范围：仅 `augmentor/`

## 结论

- `test_comment_refs_a184.py` 的 `ambiguous` 467 ≠ 464：**数据漂移**（3 条裸 `__init__.py` 引用），不是代码缺陷；改文案后回到 464，棘轮未抬。
- `test_export_census_sentinel_l177.py` 的语料规模 517/518 ≠ 510：**断言陈旧**；按现量重钉为 (137, 518)。
- `test_parametrize_blind_face_l98.py` 的 5 个 `RulerNotProven`：**子集跑的产物**，不是缺陷。

## a184：ambiguous 467 → 464

根因不是本批引入：父提交 `3eee8349b` 的树在仓外重建后实量仍是 467（`git archive` 到非 `Temp` 目录，避免语料走查跳过）。追到把 `CEILING["ambiguous"]` 钉成 464 的提交 `807ed2c6d`，逐引用对比新增的 3 条全是裸 `__init__.py`，且都在 `tests/unit/test_package_exports.py` 的 docstring：`:163` 一条、`:266` 两条。裸名在同仓有多个同名文件时只能算「指得到但不唯一」。

处置：按上下文改写成唯一形式——`augmentor/__init__.py`（两处），以及「目录里没有初始化文件」这句陈述（不再引用文件名）。歧义引用 −3 ⇒ 现量 464，与 `CEILING` 精确相等；**没有调高上限**。

## l177：语料规模 510 → 518

断言 `(n_products, n_tests) == (137, 510)` 里的 510 钉在 `73f0a49b2` 那颗树上。用 `git ls-tree -r --name-only 73f0a49b2 -- augmentor/tests` 与现量对照：新增 8 支 `.py`、删除 0 支 ⇒ 518 = 510 + 8。新增的是：

- t40 三支：`test_dependency_route_error_paths_t40.py` / `test_model_adapter_error_paths_t40.py` / `test_status_cache_clear_error_paths_t40.py`
- t90 两支：`unit/test_cli_io_jsonl_t90.py` / `integration/test_cli_jsonl_input_t90.py`
- t98 两支：`test_augment_dedup_t98.py` / `test_upload_jsonl_stream_t98.py`
- t114 一支：`test_cli_io_jsonl_domain_error_t114.py`

断言与 docstring 首行同步改成 137/518，并把上面这份逐项依据写进注释。产品面 137 未动（新增的只是测试文件）。

## l98：子集跑产物（不修）

`collected` fixture 要求整棵树：`MIN_COLLECTED_ITEMS = 3000`，且 `e2e` / `integration` 目录必须有用例。实测只用 `tests/unit` 跑（9410 条）时它报：

`RulerNotProven: 本次只采到子集：[e2e, integration] 目录一条用例都没有。盲面按整棵树量，子集跑里的「没有风险对象」不成立；请跑全量 pytest`

同一份用例在整棵 `tests` 的收集里不触发这条下限。这是尺子的自我保护（数不到东西时拒绝判干净），不是被测代码失败；本轮不为了让它绿而放宽下限。

## 验证

- `python -m pytest tests/unit/test_comment_refs_a184.py tests/unit/test_package_exports.py -q --no-cov` ⇒ **50 passed**
- `python -m pytest tests/unit/test_export_census_sentinel_l177.py -q --no-cov` ⇒ **10 passed**
- `python -m pytest tests/unit -q --no-cov -p no:cacheprovider`（整目录一次跑）⇒ **9410 passed, 2 skipped, 5 errors**（5 个 error 全是上面的 l98 子集产物）315.96 s
- 未改产品代码，只动两支测试与文档注释；未推远端。