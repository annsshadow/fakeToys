# /api/export/batch 的 datasets 数量上限（T393）

- 日期：2026-12-18
- 任务：t393（t390 round6 审计发现的 S 级可证伪缺陷）
- 来源：`docs/work/augmentor/audits/2026-12-19-004-round6-server-audit.md`
- 改动面：`augmentor/api/routes/export.py` + 新守卫 `augmentor/tests/unit/test_batch_export_dataset_cap_t393.py`
- 边界：只加请求侧数量上限，不动导出格式/落盘语义；不动 t385 的 quality.py 与审计轨迹、不动 t390 报告本身；无新依赖；无真实域名/密钥。

## 1. 缺陷与取证

`/api/export/batch` 的 `BatchExportRequest.datasets`（`export.py:60-64`）只做 `Dict[str, str]`
类型标注、无长度约束，端点在 `run()` 里逐个 `datasets[name] = load_items(path)` 把每份文件
**全量读进内存**（`:127-129`）。这是「小请求体大内存」形态：请求体只是路径字符串映射、
很便宜，但每个条目都触发一次真读文件——攻击者用 200 个合法路径就能用小请求体撬动大内存。

对照 A402（`dataset_tools.py:60-68, 786-792, 891-898`）已给 merge 的 `inputs`、aggregate 的
`datasets` 各上了 100 出厂上限、超出即 400 拒；判据守卫 `test_request_and_receipt_bounds_l309.py`
只覆盖了那两个端点，**漏了 export/batch** 这一格。

t390 审计实测：101 / 200 个合法路径的 batch 请求都返回 200，且真读了 N 份文件（探针计数 = N）。

## 2. 修法（对齐 A402 既有约定）

- 常量 `MAX_BATCH_EXPORT_DATASETS = 100`（`export.py:26-32`），注释写明来源 t393 与
  「对齐 A402 的 MAX_MERGE_INPUTS / MAX_AGGREGATE_DATASETS」。
- 校验**前置于 `load_items` 循环**：`batch_export()` 的 `try:` 块一进来、`resolve_data_dir()`
  之前就检查 `len(request.datasets) > MAX_BATCH_EXPORT_DATASETS`，超限即
  `HTTPException(400, f"datasets 最多 100 个，当前 {N} 个")`（错误形态/文案与 merge/aggregate
  同一口径）。因为校验在构造 `run()` 之前，超限时一格文件都没读。
- 请求面不接受覆盖（客户端自己抬高上限就是绕过这道闸），数字为出厂默认。

## 3. 可证伪守卫

新文件 `test_batch_export_dataset_cap_t393.py`（零 parametrize，不碰 l97/l98 的普查读数）：

1. `test_over_cap_returns_400_without_reading_any_file`：101 路径 ⇒ 400，且把
   `api.routes.export.load_items` 换成探针，**断言超限请求一次都没调到它**。
   这是可证伪点——判据一旦被去掉，请求就进循环读第一份文件、探针立刻记到调用、用例变红；
   单纯断言 400 不够（那也可能来自后面读文件失败）。
2. `test_exactly_at_cap_still_exports`：恰好 100 路径 ⇒ 200、`success=true`、结果 100 项
   （上限不是把端点关掉）。

**RED → GREEN 原文**：

先把判据短路成恒假（`if False and len(...) > MAX:`），101 路径请求落到循环、真读了全部
101 份文件并落盘，返回 200：

```
E       assert 200 == 400
E        +  where 200 = <Response [200 OK]>.status_code
tests\unit\test_batch_export_dataset_cap_t393.py:91: AssertionError
1 failed, 1 passed, 1 warning in 9.63s
EXIT=1
```

恢复判据后：

```
python -m pytest tests/unit/test_batch_export_dataset_cap_t393.py -q -o addopts="" --no-cov
..                                                                       [100%]
2 passed, 1 warning in 1.04s
EXIT=0
```

## 4. 全量门禁

```
cd augmentor && python -m pytest --cov=augmentor --cov-fail-under=99 -q
10943 passed, 2 skipped, 6 warnings in 791.50s
TOTAL 16718 85 4633 58 99%
Required test coverage of 99% reached. Total coverage: 99.33%
EXIT=0
```

定向（attempt 2 复跑）：

```
cd augmentor && python -m pytest tests/unit -q -o addopts="" -k "export or batch or bounds"
502 passed, 1 skipped, 8823 deselected
EXIT=0
```

## 5. 未做 / 理由

- 没有给导出格式/落盘路径加限制：本轮只收「请求侧列表长度」这一格，其余不属 t393 范围。
- 没有改 A402 已有的 merge/aggregate 上限或文案：复用同一约定，避免两套口径。
- 没有加请求面覆盖参数：与 A402 一致，出厂上限不接受客户端覆盖。

## 验证结果

- 全量：10943 passed / 2 skipped / 覆盖率 99.33%（门槛 99%）/ EXIT=0。
- docs 门禁：`node scripts/check-docs-integrity.mjs` → 失效 0 / EXIT=0。
- 注入反证（attempt 2 复跑）：删掉上限判据后 `assert 200 == 400`（101 路径被真读并导出），恢复后 2 passed。
- 连带棘轮（只改计数与行号，不放松判据）：
  - `test_export_census_sentinel_l177.py`：语料 (137, 499) → **(137, 500)**（只加本任务的守卫文件，产品面 137 未动）；
  - `test_http_exception_passthrough_l265.py`：`MEASURED_PRODUCERS` 73 → **74**、`MEASURED_INDIRECT_RAISERS` 39 → **38**（export/batch 的新增判据是直接 `raise HTTPException(400)` 的一只出声函数，闭包总数不变）；
  - `web/src/schemas/full-schemas.ts`：三处 `api/routes/export.py` 行号注释 27/33/39 → **35/41/47**（新增常量使三个响应模型下移）。
