# t396 修复 a184 残余 dead_line 并归因重钉三个阈值棘轮

## 元数据

| 字段 | 值 |
|---|---|
| 任务 | t396（timeline tree-3cdad65818f4113b，承接 t391 只读复核） |
| attempt | ed12db60-2f70-441c-b6df-7fe1599281d3 |
| 执行主体 | sec-doc-audit-magpie（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 基线 HEAD | `b8450d6bb524c1095c13fa073f98528e0230da82`（测量时；团队并行推进，分支持续前移） |
| 判定 | 完成：4 条 dead_line 清零、三格棘轮按干净克隆重钉、8 份 laiyipao 台账补可证字段；a184 两树全绿 |

## 依据与范围

- 来源：t391 只读复核（dead_line 4 条、三格棘轮漂移 475 vs 466 / 429 vs 425 / 1474 vs 1463），以及本任务的三项收口要求。
- 写域（仅文档/测试/台账）：`augmentor/OPTIMIZATION_LOOP_2.md`、`augmentor/docs/ops/augmentor-t362-fake-success-census-export-contract.md`、`augmentor/tests/unit/test_comment_refs_a184.py`、`laiyipao/docs/ops/2026-12-23-t30{8,11,12,17,19,24,37,41}-*.md`、本台账。
- 未碰业务代码；未碰其他成员在途文件；未跑 Docker。

## 改动

| # | 文件 | 位置 | 前 | 后 | 依据 |
|---|---|---|---|---|---|
| 1 | `augmentor/OPTIMIZATION_LOOP_2.md` | 96、245、4867 | 反引号引用 `tests/integration/test_api.py:479` | 散文「test_api.py 原 479 行……（该契约现行用例已改为 400）」 | 479 现为空行；当年两支用例 docstring 的「应返回 500」已随 A280 改成 400（现行 400 用例在其上方），重钉到 500 会误导 ⇒ 按 A148 口径把历史落点降为散文 |
| 2 | `augmentor/docs/ops/augmentor-t362-fake-success-census-export-contract.md` | 19 | `augmentor/pipeline.py:977-980` | `augmentor/pipeline.py:981`（注「t396 重钉，原 977-980 为注释跨度」） | 真文件在 `augmentor/augmentor/pipeline.py`；977-980 是解释判据的注释，981 行 `if formats is not None:` 才是 A343 族判据的实码 |
| 3 | `augmentor/tests/unit/test_comment_refs_a184.py` | CEILING / SCRATCH_PAIR | ambiguous 466、runtime_ns 425、SCRATCH_PAIR 1463 | 475、429、1474（各带 t396 重钉注） | 干净 worktree 实测：钉时提交上逐格复现旧值，现 HEAD 三格同步上移；见下节归因 |
| 4 | `laiyipao/docs/ops/` 8 份台账 | 标题下 | 无元数据块 | 元数据补录块 | 见下节 P3 |

## 归因与判定

### P1 dead_line

- `test_api.py:479` 三处：目标行已空，且被引契约已由 500 改为 400 ⇒ 不做「重钉到别的 500 断言」（不存在），降为不带反引号的历史散文，名字锚点保留。
- t362 台账那处：路径按 augmentor 相对坐标本就指向 `augmentor/augmentor/pipeline.py`，只需把行号从注释跨度挪到实码行。

### P2 三格棘轮的干净克隆归因

在独立 git worktree（非共享工作树、不含 Temp 目录段）里测量同一份普查：

| 树 | 扫描面 | 定位引用 | ambiguous | runtime_ns | scratch + scratch_missing |
|---|---|---|---|---|---|
| 钉时提交 `86be54960` | 814 | 7356 | **466** | **425** | **1463**（0 + 1463） |
| 现 HEAD `b8450d6bb` | 830 | 7499 | **475** | **429** | **1474**（0 + 1474） |
| 差值 | +16 | +143 | +9 | +4 | +11 |

- 钉时提交上三格与常数逐格一致 ⇒ 常数没有「早就错」，只是随语料前移。
- 增量全部落在非 live 档，live 同步 5002 → 5121；来源是两卷优化账本、API/架构文档与 docs/ops 台账的持续增长（t391 逐文件归因：两卷账本占绝大多数；runtime_ns +4 = t356 台账 3 + t353 台账 1）。
- 作者树与干净克隆的两档**和**同值 1474（作者树分解 2 + 1472，干净克隆 0 + 1474）⇒ 正是只钉和的理由。
- 「corpus 只收 tracked」评估：不做。现有判据是 tracked 目录集 + Temp 草稿两档语义（A128），只收 tracked 会让 scratch 两档失去意义，超出最小修正范围。

### P3 laiyipao 台账元数据

- 可证字段来源：团队任务记录（`.agent-teams/faketoys-swarm/team.json`，不入仓）与 `git log` 提交记录；独立验收结论只引自复核任务的历史 output。
- 已补 6 份（attempt、执行主体、日期、状态、独立验收）：t311 ← t318 PASS；t312 ← t320 PASS（另报 1 非阻断缺陷）；t317 ← t329 PASS；t319 ← t331 PASS；t324 ← t336 PASS（t333 预写验收卡）；t337 ← t338 PASS。
- 不可证 2 份：t308 无独立验收任务；t341 的独立验收 t346 仍 pending（完成后再补，不硬填）。
- 复核任务 output 里的个人临时目录绝对路径一律不转录。

## 验证与遗留

- `cd augmentor && python -m pytest tests/unit/test_comment_refs_a184.py -q --no-cov` → **27 passed**（共享作者树）。
- 同一命令在干净 worktree（HEAD `b8450d6bb`）→ **26 passed, 1 skipped**（skip 是需要作者工作树的 L79 精确计数，干净 CI 克隆里按设计跳过）。
- `git diff --check` → 无空白错误；仓库无 markdownlint 配置，引用存在性由 a184 本身（0 failed）与逐条行号核对承担。
- 遗留：t341 台账待 t346 完成后补录；两卷优化账本仍在增长，棘轮会再次漂移，下次碰到时按本次方法在干净 worktree 重钉即可。
