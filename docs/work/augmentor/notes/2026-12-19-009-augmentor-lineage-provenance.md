# augmentor 产物血缘：input 不再写死空串（t416）

- 日期：2026-12-19
- 来源：t404 审计候选 B（`docs/work/augmentor/notes/2026-12-19-008-augmentor-task-state-lineage-audit.md` §2）
- 改动：`augmentor/augmentor/pipeline.py`（3 处）、新测试 `augmentor/tests/unit/test_pipeline_input_lineage_l215.py`

## 1. 影响表：谁读产物的 input

| 消费点 | 位置 | 影响 |
|---|---|---|
| 导出格式（alpaca / sharegpt / chatml / …） | `augmentor/export.py:80,100,120,217`、`augmentor/export_enhanced.py:226,293` 都是 `"input": item.get("input", "")` | 产物 input 现在带原始上下文 → 导出的 input 不再恒空；类型仍是字符串，向后兼容 |
| Web 展示 schema | `web/src/schemas/full-schemas.ts:193` `input: z.string()` | 类型不变（仍是 string），无需改 |
| 数据集统计/过滤 | `api/routes/data.py` 的 field_statistics / filters 按任意字段名工作（测试 `test_api_dataset_system_tools.py:230,517` 用 "input" 作为字段名） | 字段仍存在、仍是字符串，行为不变 |
| 质量打分 | `pipeline.py` `_filter_by_score` 只把 instruction/output 传给 `quality_scorer.score`（:288-292）；`augment_seed` 的 `items_to_score` 只放 original/generated/output（:905-909） | **不读 input**，打分语义不变 |
| 去重 | `augmentor/dedup.py` 默认 `text_key="instruction"`（:773/:821/:836/:860） | 默认键不含 input；只有调用方显式以 input 为 text_key 时才会看到真实值（那本来也是它要的语义） |
| 演示数据 | `api/routes/data.py:665-685` 的 `"input": ""` | 静态 demo 数据，与 seed 血缘无关，未改 |
| 测试夹具 | `tests/conftest.py:114-134` 等 `"input": ""` | seed input 为空 → 产物仍为空串，既有断言不变 |

结论：schema 不变（input 仍是 string，只是可能非空），无消费者依赖「input 必为空」。

## 2. 修复（最小、可追溯、向后兼容）

- `_parse_variants(self, response, output, seed_input: str = "")`：产物 `"input": seed_input`；两个调用点（同步 `_generate_variants`、异步 `_agenerate_variants`）传 `item.get("input", "")`。
- `_filter_by_score`：`"input": item.get("input", "")`。
- `augment_seed` 质量重建分支：`"input": seed_item.get("input", "")`。

拿不到 seed 时保持空串（默认参数 / `get(..., "")`），不伪造；seed 没有 input 字段时行为与旧版完全一致。

**行数中性**：augmentor 有一族「行号引用审计」测试（`test_comment_refs_a184.py` / `test_line_ref_content_audit_l342.py` 等）把文档里的 `pipeline.py:NNN` 钉到具体代码内容上。本次刻意不改变 `pipeline.py` 的行数（注释写成行内、不加行），实测本改动的行数增量为 **0**，因此这些审计的行号不因本改动漂移。

## 3. RED → GREEN

新测试 5 条（parse / generate / filter / 质量重建 / seed 无 input 保持空串）。

GREEN：`python -m pytest tests/unit/test_pipeline_input_lineage_l215.py -q -o addopts=""` → `5 passed`。

RED（把三处修复临时回退成 `"input": ""`，随后按字节还原、SHA256 一致）：
```
AssertionError: assert ['', ''] == ['原始上下文', '原始上下文']
AssertionError: assert {''} == {'原始上下文'}
AssertionError: assert ([{'instruction': '变体', 'input': '', 'output': '答案'}] and '' == '原始上下文'
AssertionError: assert {''} == {'原始上下文'}
4 failed, 1 passed
```
（第 5 条「seed 无 input → 保持空串」按预期仍绿。）

注入文件 `augmentor/pipeline.py` 的前后 SHA256 一致（脚本内断言 `restored hash equal: True`）。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 `python -m pytest tests/unit/test_pipeline_input_lineage_l215.py -q -o addopts=""` | EXIT=0（5 passed） |
| `python -m pytest tests/integration -q` | EXIT=0（1595 passed） |
| 全量 `python -m pytest -q -o addopts=""` | **EXIT=1：1 failed / 10951 passed / 2 skipped**。唯一失败 `tests/unit/test_export_census_sentinel_l177.py::test_scanned_corpus_scale`：`AssertionError: 语料规模现量 (137, 501)，实得 (137, 502)（t404 断点产物缺失续传 +1）` —— 是并发任务 t404 新增 `tests/unit/test_checkpoint_output_loss_t404.py` 让全仓测试文件数 501→502，与本改动无关；等 t404 落盘/更新 census 后复跑即可。 |

正式复跑（t404 收口后）：`python -m pytest -q -o addopts=""`。

未 git add/commit/push；未碰 `.local.keys`。
