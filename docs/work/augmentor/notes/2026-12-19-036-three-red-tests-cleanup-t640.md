# 清理三条既有红测试：l342 名册 / a184 / l98（T640）

- 日期：2026-12-19
- 任务：t640
- 性质：逐条取证后分类处理。**0 条真缺陷**，未改产品代码；只重钉名册/活引用。
- 门禁：全量 `python -m pytest -q` → **11022 passed / 2 skipped**，覆盖率 **99.33%**，EXIT=0；
  `node scripts/check-docs-integrity.mjs` → EXIT=0。

## 1. 三条红的取证与处置

### 1.1 `test_line_ref_content_audit_l342::test_every_drift_cell_has_its_content_pinned`

**证据**（live 单元 vs `CONTENT_ROSTER` 的差集）：

```
EXTRA: ('OPTIMIZATION_LOOP.md', 'augmentor/cli/parser.py:275-281', 'help="数据集A的展示名（缺省取文件名 stem）")')
       ('OPTIMIZATION_LOOP.md', 'parser.py:275-281',                'help="数据集A的展示名（缺省取文件名 stem）")')
       ('OPTIMIZATION_LOOP.md', 'parser.py:444',                     'audit_parser.add_argument("--input", ...')
       ('OPTIMIZATION_LOOP.md', 'augmentor/pipeline.py:213-218',    '的症状是「异步档生成的变体风格不一样」…')
       ('OPTIMIZATION_LOOP.md', 'augmentor/streaming.py:328',       'elif _is_single_json_value(f):')
MISSING: 同一批 ref 的旧内容（compare key-fields / parser.py:440 / result.append({ / Yields:）
```

**判定：名册过期，不是代码缺陷**。并行成员在 `parser.py`、`pipeline.py`、`streaming.py` 插行/改动后，
同一 ref 的落点内容变了；其中 `parser.py:440` 那条文档引用本身已被并行成员改成 `:444`。

**处置**：按任务要求**只动名册**（同一 ref 更新内容；`440` 条目替换为 `444`）。判据（`_live_cells` 的
提取与双向相等）一字未改，`MEASURED_CONTENT_CELLS` 不变（5 换 5）。这些 ref 的语义漂移属既有
A357 族，本轮只钉现量、不改文档。

### 1.2 `test_comment_refs_a184::TestHardZero::test_no_line_reference_lands_on_a_non_code_span`

**证据**（dead_line 两条）：

```
OPTIMIZATION_LOOP_2.md:273   `augmentor/cli/parser.py:491`
tests/integration/test_cli_api_preview_default_parity_t638.py:4  `parser.py:166`
```

- 第一条是 A308 指「CLI `--registry-path` 默认值」的活引用；该参数现在在 `parser.py:495`。
- 第二条是 t638 守卫 docstring 指「preview `--format` 默认」；该行现在在 `parser.py:163`。

**判定：活引用因插行平移，不是代码缺陷**。**处置**：按现量重钉 `491 → 495`、`166 → 163`（指向同名符号）。

### 1.3 `test_parametrize_blind_face_l98::TestDynamicIdMakerFace::test_the_dynamic_face_sees_every_blind_site_by_name`

**证据**（全量里的断言原文，逐轮）：

```
assert len(blind_tests) == MEASURED_BLIND_TESTS   → AssertionError: 126            (钉 125)
assert len(exempt_sites(rows)) == MEASURED_EXEMPT_SITES → AssertionError: assert 37 == 36
```

**判定：名册过期，不是环境缺语料**。单跑该文件时报的是 `RulerNotProven`（收集数 < 3000），
那是这把尺子「必须整场收集才有意义」的自我保护，不是 `data/` 语料缺失；全量里它正常执行，
只是三个计数过期。

**处置**：`MEASURED_BLIND_TESTS` / `MEASURED_BLIND_SEEN` `125 → 126`、
`MEASURED_EXEMPT_SITES` `36 → 37`。未改任何断言或判据；同一次全量里 `MEASURED_CALLS`、
`MEASURED_TIERS`、三种站点名册与 hazard roster 都已绿。

## 2. 注入反证

无。三条都不是真缺陷，本轮没有「先红后绿」的代码修复；按任务规则，注入反证只对真缺陷修复要求。
名册重钉的「承重」由它们各自的精确相等断言本身承担（旧值当场红，新值才绿）。

## 3. 门禁

| 命令 | 结果 |
|---|---|
| `cd augmentor && python -m pytest -q` | EXIT=0：**11022 passed / 2 skipped**；覆盖率 **99.33%** |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

## 4. 改动文件

- `augmentor/tests/unit/test_line_ref_content_audit_l342.py`（名册）
- `augmentor/OPTIMIZATION_LOOP_2.md`（A308 的活引用 491 → 495）
- `augmentor/tests/integration/test_cli_api_preview_default_parity_t638.py`（docstring 166 → 163）
- `augmentor/tests/unit/test_parametrize_blind_face_l98.py`（三个计数）

## 5. 边界

- 未改产品代码；未 git add/commit/push；未碰 `.local.keys`。
