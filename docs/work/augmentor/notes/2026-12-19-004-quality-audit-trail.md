# 质量评分可审计轨迹：取证 + 最小 run log 切片（T385）

- 日期：2026-12-18
- 任务：t385（默认关闭、可证伪的质量评分审计轨迹）
- 改动面：`augmentor/augmentor/quality.py` + 新守卫 `augmentor/tests/unit/test_quality_audit_t385.py`
- 边界：没有改三维计算与 t375 judge 语义，没有改 /metrics、数据集卡、版本去重；没有加外部依赖。

## 1. 取证结论（先查再动手）

### ① 是否已有评分审计 / 持久化链路？

**没有完整的审计链路。** 现有的落点只有两处，且都不可当审计：

- **断点的质量分**：`augmentor/augmentor/checkpoint.py:32` 的 `quality_scores: Dict[int, float]`，
  由 `update_progress(..., quality_score=...)` 写（`:511-538`），落盘为 `:409-412`。
  它只存**总分**，以条目下标为键，是「断点续传用的聚合」而不是逐次 run log：
  没有三维分、没有 judge 元数据、没有输入标识、没有通过/失败原因。
- **API 的质量报告**：`augmentor/api/routes/quality.py:146-167` 现算 `batch_score` 并聚合成响应，
  不落任何记录。

全仓搜索 `quality_score|judge_evaluated|QualityScore|record.*score|audit.*quality`
只命中上述断点字段与内存计算结果，没有 `quality` 的审计文件/表/日志落点。

**结论**：没有可接入的既有审计链路 ⇒ 按任务要求做最小 run log 切片（而不是另建一套大系统）。

### ② 稳定输入标识？

用**内容 sha256**：对 `[original, generated, output, include_semantic]` 的规范 JSON
（`ensure_ascii=False, sort_keys=True`）取 sha256。理由：

- 内容哈希是本仓认的版本身份（t366 的 `data_sha256` 就是同一口径）；
- 不能用分隔符拼接：它不是单射，`["a", "b\x00c"]` 与 `["a\x00b", "c"]` 会撞
  —— 嵌入缓存那一格已经实测过同形缺陷（见 `quality.py` 的 `cached_encode` 注释）。

审计键 = sha256(输入 sha256 + 质量器版本 + judge 开关/权重 + 阈值)：同输入但不同 judge
口径不会被误去重。

### ③ 默认关闭如何保证零行为变化？

`QualityScorer(..., audit_log_path=None)` 是默认值；`_audit()` 第一行就是
`if not self.audit_log_path: return`，不建目录、不写文件、不做哈希。返回的 `QualityScore`
在开关两态下逐字段相等（守卫 `test_returned_score_is_unchanged_when_audit_is_on`）。
与 t375 的 judge 参数同一先例：**构造参数开关，不接线 config**（`pipeline.py:117` 只传
threshold/weights），所以 `config.yaml` 与 `QualityConfig` 一字未动。

## 2. 实现（最小切片）

- 构造参数 `audit_log_path: Optional[str] = None`（默认关闭）。
- 开启时每次 `score` / `batch_score` 的每条结果追加一行 JSONL，字段：
  `timestamp`（UTC ISO8601）、`scorer_version`（`QUALITY_SCORER_VERSION`）、
  `key`（审计键）、`input_sha256`、`include_semantic`、`ok`、`threshold`、
  `judge_enabled`、`judge_weight`、`semantic_similarity`、`relevance`、`diversity`、
  `total_score`、`passed`、`judge_score`、`judge_reliable`、`judge_evaluated`。
- judge 坏响应（`QualityError`）落一条 `ok: false` + `error` 的记录再原样抛出，不静默。
- 幂等：进程内去重表按 `key` 去重，**有界**（`_AUDIT_DEDUPE_MAX = 1024`，超出淘汰最旧）；
  跨进程重复由记录里的 `key` 交给消费者去重。
- 写失败只 `logger.warning`，不影响评分返回值。
- 只读查询：就是普通文件读取（无新 API、无网络）。例如：

```
python -c "import json,sys; [print(json.loads(l)['input_sha256'], json.loads(l)['total_score']) for l in open(sys.argv[1], encoding='utf-8')]" <audit.jsonl>
```

## 3. RED → GREEN 原文

先写守卫再实现。旧代码上（没有 `audit_log_path`）**8 failed / 1 passed**，首条原文：

```
E       TypeError: QualityScorer.__init__() got an unexpected keyword argument 'audit_log_path'
tests\unit\test_quality_audit_t385.py:26: TypeError
```

实现后：

```
cd augmentor && python -m pytest tests/unit/test_quality_audit_t385.py -q --no-cov
9 passed
```

覆盖的判据：默认关闭零写入；开关两态返回值逐字段相同；一次 score 恰好一条且字段齐全、
sha256 稳定；同输入重复调用（score ×3 + batch ×3）文件仍只有一条；batch 每条不同输入各一条；
坏 judge 响应记录为 `ok:false` 且带错误原文；不可写路径只告警；去重表有界。

## 4. 全量门禁

```
cd augmentor && python -m pytest --cov=augmentor --cov-fail-under=99 -q
10941 passed, 2 skipped, 6 warnings in 548.31s
TOTAL 16711 85 4630 58 99%
Required test coverage of 99% reached. Total coverage: 99.33%
exit 0
```

中间一次全量跑出 1 failed（`tests/unit/test_pattern_disjoint_exempt_l329.py::TestTheExemptionIsSound::test_the_exempted_shapes_are_really_flat_in_time`）。
它是计时型守卫、单独重跑即过（A286 记过这一族在共享工作机上会假红），与本轮改动无关；第三跑全绿。

### 4.1 本轮连带重钉（如实记，判据未松）

`quality.py` 中段插入后，在册活引用与棘轮读数按现量重钉：

- `OPTIMIZATION_LOOP.md` 的 `augmentor/quality.py:175-179` → `:257-261`、`:347-359` → `:546-557`
  （第二条重钉之后从漂移档回到 `name_hit`）。
- `test_doc_line_refs_l79.py`：`code_but_no_name_match` **131 → 130**；
  `test_line_ref_content_audit_l342.py`：`MEASURED_CONTENT_CELLS` **95 → 94**。
- `api/main.py` 的活引用随并行提交 `174f53b48` 的插行按现量重钉
  （`117-123 → 118-124`、`119-120 → 120-121`、`42-45 → 43-46`、`42 → 43`、
  `197 → 199`、`216 → 218`、`240 → 242`、`150 → 151`），
  并把 `test_comment_refs_a184.py` 的 `CEILING["dead_line"]` **6 → 0**、
  `FLOOR["anchor_claims"]` **34 → 35**。
- 语料普查：`test_export_census_sentinel_l177.py` **(137, 498) → (137, 499)**
  （只加本任务的守卫文件，产品面 137 未动）。
- 行尾：`OPTIMIZATION_LOOP.md` / `OPTIMIZATION_LOOP_2.md` 等保持无 CRLF；
  卷二正文里那**一个字面 CR** 字节（行尾守卫讲的就是它）在改写中一度被折成 LF，
  已按字节恢复，并由 `test_backlog_closure_l242` 的行尾守卫确认。

## 5. 未做 / 理由

- **没有接线 config / pipeline**：与 t375 judge 参数同一先例（构造参数开关）。要接线是产品决定（配置面 + 文档 + 默认值）。
- **没有做审计轮转/清理**：JSONL 是只追加文件，长期运行会增长；本切片只保证「默认不写」与「进程内有界去重」，文件生命周期留给后续（与 history.jsonl 的封顶问题同族）。
- **没有跨进程去重**：`path_lock` 是进程内锁（A355）；跨进程重复由 `key` 让消费者去重。
- **没有做读取 API**：任务允许「文件读取或既有 API 出口」，文件即出口，不新增端点。
