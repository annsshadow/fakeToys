# augmentor 剩余可做项盘点（只读）与 A349 决策草案

- 日期：2026-12-16
- 工作树：`D:\WORKSPACE\fakeToys`，分支 `opt1000/laiyipao-r660`，HEAD `c23c2868d`；`git status` 只有未跟踪的 `analyze_maps_tmp.py`
- 主输入：`augmentor/OPTIMIZATION_LOOP_2.md`（`wc -l` 7039 行 / 2127155 字节，`sha256 c3c1e8bcf11ac6e6f6f67bb93d378f01c5635ad4f7067630f384e971ad33f134`）
- 纪律：只读盘点。只写本文件；未改任何代码、未改 `OPTIMIZATION_LOOP_2.md`、未 `git add/commit/push`。

## 一、结论（TL;DR）

1. 账本卷二 Backlog A/B 共 **180 个表行**（A 152 / B 28），**每一行都带终局标记**（已修 / 已收口 / 已关闭），**0 行未闭合**；最后一轮是 `L343`（行 7020，2026-11-14）。
2. 全量门禁现量：`cd augmentor && python -m pytest` ⇒ **10791 passed / 2 skipped / 0 failed**，覆盖率 **99.34%**（门槛 99%），517.39 s，exit 0。任务口径的期望（10791 passed / 2 skipped / ≥99%）三项全部命中。
3. 分类结果：**可自行实施 0 项**（唯一同类项「账本补记 L344–L346」已由 captain 另派的子代理承接）；**需产品口径 3 项 + 1 项诚实声明**（A355 / A376 / A384，以及 A271 五节「无消费者可关」）；**不建议做** 5 类（重开已结案行、订正历史「待拍」字眼、A349 扩面等）。
4. A349：**② 已在 L299 落地，① 已在 L342 落地，③ 已被 ① 取代** ⇒ 我的草案是「不再拍板、维持现状（③）」，不建议再扩名册。详见第五节。

## 二、全量门禁现状

| 项 | 读数 | 取证 |
|---|---|---|
| 命令 | `cd augmentor && python -m pytest` | 本会话后台任务全量运行 |
| 用例 | **10791 passed, 2 skipped, 6 warnings in 517.39s (0:08:37)** | exit code 0 |
| 覆盖率 | **99.34%**（汇总行 `TOTAL 16221 83 4508 54 99%`；输出 `Required test coverage of 99% reached`） | pytest-cov 汇总 |
| 2 支 skip | `tests/unit/test_config_gates_l82.py:573`、`tests/unit/test_upload_ceiling_l87.py:580` | 作者工作树条件跳过（与历史同族），不是跳过失败 |
| 历史对照 | 2026-11-15 文档读数 **10737 passed / 2 skipped / 99.37%**（648.61 s） | `docs/work/cross/ops/2026-11-14-001-current-state.md:16-17` |

本会话没有跑前端 `npm test`、文档站构建、Rust 构建或远程部署，本报告不声称这些面。两支 skip 的原文是中文、被 Windows 控制台代码页打乱，故只引用文件与行号。

## 三、账本现态（数字可复核）

| 分节 | 起始行 | 表行数 | 状态 |
|---|---:|---:|---|
| Backlog A（质量缺口） | 218 | 152 | 全部带终局标记 |
| Backlog B（功能增强） | 459 | 28 | 全部带终局标记 |
| 循环日志（L101 → L343） | 495 | 231 个 `###` 轮次块 | 最后一轮 `L343` 在行 7020 |

- 末格归类：**已收口约 110 行、已关闭约 41 行、已修 29 行**（合计 180；写法含 `~~M~~` / `~~S~~` / `**已收口（Lx）**` 等多种，按“是否带终局标记”而非定级符号归类）。
- 仍有 **85 行**正文含「待拍」字样，但全部带终局标记。按 `docs/work/cross/ops/2026-11-14-001-current-state.md:99` 的口径：这些是历史叙述，不是开着的待办。
- 全账只有两处字面「留待拍板」：行 **5558**（L298：A356 ② 读侧有限重试 / ③ 500 还是 503、与 A280 同批）与行 **5572**（L299：A349 ① / ③）。两者后来都已收口：
  - A356（行 353）末格 `~~M~~ 已修（L337）`：L337 把读侧整段读改为 3 次 / 10 ms 重试，耗尽回 **503** + 中文固定文案（行 6830-6837）。
  - A349（行 339）末格 `~~M~~ 已修（L342）`：整档逐枚点名（行 7004-7007）。
- **账本落后代码至少三轮**：账本最后是 L343（行 7020），而代码/测试里已有 L345/L346：`augmentor/api/stage_gate.py:4` 写「L345 / A271」、`augmentor/api/main.py:488`、`augmentor/api/deps.py:1023`、`augmentor/tests/unit/test_stage_gate_enforcement_l345.py`、`augmentor/tests/unit/test_stage_gate_pipeline_l346.py`（提交 `7ca39c341` / `86e041919`，2026-11-15）；`docs/work/cross/ops/2026-11-14-001-current-state.md:103-150` 记录这两轮，行 154 起还有 L348 的终局盘点。账本补记正是本次另一子代理在做的事。
- 早期「已关闭」行不是空关闭：抽查 A201（行 222）、A205（行 226）、A208（行 229）、A270（行 235）、A275（行 240）、A277（行 242）、A302（行 267）、A312（行 277）、B201（行 463）、B225（行 487），每行正文都写了已实现内容、定性结论或并入的新守卫。

## 四、分类清单

### 4.1 可自行实施

| 项 | 证据（file:line） | 状态 / 建议 |
|---|---|---|
| 账本补记 L344–L346 | 账本末轮 `augmentor/OPTIMIZATION_LOOP_2.md:7020` 是 L343；代码侧 `augmentor/api/stage_gate.py:4`、`augmentor/api/main.py:488`、`augmentor/tests/unit/test_stage_gate_enforcement_l345.py`、`augmentor/tests/unit/test_stage_gate_pipeline_l346.py` | **已被 captain 另派的子代理承接**（任务原文：另有子代理正在改它）；本代理不重复、不改账本 |
| 其余 | — | **无**。A349 名册的重钉已在守卫侧完成（`augmentor/tests/unit/test_notcommit_full_roster_l342.py:18-23`），不构成新的可做项 |

### 4.2 需产品口径

| 项 | 证据（file:line） | 建议动作 |
|---|---|---|
| A355 跨进程写锁 / 部署形态 | `augmentor/OPTIMIZATION_LOOP_2.md:351`；`augmentor/augmentor/atomic_write.py:162`（`def path_lock(file_path: Any) -> threading.RLock`） | **不改**。生产单进程下进程内锁已覆盖：`docs/work/cross/ops/2026-11-14-001-current-state.md:62` 判纸面风险；决策记录题 3 答「先用单进程」（`docs/work/cross/notes/2026-11-14-001-l331-reopen-decisions.md`，本报告读的是 `git show 72044f95a:docs/plans/2026-11-14-l331-reopen-decisions.md`）。部署改多 worker / 多实例时另立新台账，同批拍 ① 文件锁 / ② 单写者队列 / ③ 乐观并发 |
| A376 DiskCache 跨实例互抹 | `augmentor/OPTIMIZATION_LOOP_2.md:393`；`augmentor/augmentor/cache.py:255`（`_save_metadata`）、`:329`（`_enforce_size_limit`） | **同上**。其中 ② 增量索引格式还涉存量 `_metadata.json` 迁移；③ 改构造器身份语义 |
| A384 配置跨进程并发 + YAML 注释 round-trip | `augmentor/OPTIMIZATION_LOOP_2.md:409`；`augmentor/augmentor/config.py:1212`（`save_config`）、`augmentor/api/routes/config.py:219`（`update_config`） | **同上**。注释那一半（A152②）需 `ruamel.yaml` 类 round-trip，是独立的依赖决策 |
| A271 五节「无消费者可关」 | `docs/work/cross/ops/2026-11-14-001-current-state.md:116-118`、`:169`；`augmentor/api/stage_gate.py:32`（`STAGE_ENDPOINTS`） | **无动作**。真接出消费者时补映射并同批重钉守卫 |

### 4.3 不建议做

| 项 | 证据（file:line） | 理由 |
|---|---|---|
| 重开卷二已结案的 27 笔 | `augmentor/OPTIMIZATION_LOOP_2.md:6614-6623`；`docs/work/cross/ops/2026-11-14-001-current-state.md:68-70` | L331 明写「不实现、不留待拍」；后续真出问题另立新台账，不重开这些行 |
| 订正 / 删除历史「待拍」字眼或两处「留待拍板」 | 行 5558 / 5572；`docs/work/cross/ops/2026-11-14-001-current-state.md:99` | 两处均已由 L337 / L342 收口；账本纪律是历史不改写、净零行 |
| A349 再扩名册或回退 ① | 行 339、7004-7007；`augmentor/tests/unit/test_notcommit_full_roster_l342.py:135-168` | ① 已整档逐枚点名，扩面只增加每轮重钉成本（见第五节） |
| 把 `context` 闸做成可见效果 | `docs/work/cross/ops/2026-11-14-001-current-state.md:137` | `ContextAugmentor` 构造后全文件零引用，关掉零效果，做了是假绿 |
| 为 A355/A376/A384 直接写跨进程锁 | 同 4.2；`augmentor/augmentor/atomic_write.py:162` | 无部署需求，且会引入 OS 特定失败档与对外语义变更 |

## 五、A349 决策草案

### 5.1 事实基线（先更正「当前已有 ②」）

- **②**：L299 落地（行 5572-5579）。名册 `NOTCOMMIT_BATCH_HASHES` 254 枚（`augmentor/tests/unit/test_ledger_hash_reachability_l270.py:399`），站点 / 格 / 哈希三数分别钉在 `:393-395`。
- **①**：**L342 已落地**（行 7004-7007）：「整档 730 站点、423 枚唯一哈希全部逐枚点名，双向精确相等」。守卫 `augmentor/tests/unit/test_notcommit_full_roster_l342.py`：docstring `:3-11`、常数 `:22-23`（`MEASURED_ALL_HASHES = 424`、`MEASURED_NOTCOMMIT_SITES = 731`）、`:135` 逐枚点名、`:143-145` 规模钉住、`:164-168` 明写 ② 是 ① 的子集。
- **③**（维持现状并在 docstring 承认盲区）已被 ① 取代：盲区不再是盲区。
- **现量差**：账本行 7005 写 730 站点 / 423 枚，守卫常数是 731 / 424（`test_notcommit_full_roster_l342.py:18-23` 注明是 2026-12-15 历史重写后重钉的读数）。按历史不改写纪律，只记录差 1，不在本报告之外订正。

### 5.2 我的决策草案

**选 ③（维持现状），不再拍板、不再扩面。** 具体：

1. 不重开行 339，不新增名册，不回退 ①。
2. ② 的 254 枚名册保留：它校验的是分类谓词 `batch_citation_rows()`，与 ① 的「哈希写错一位」是两种失败形；`:166-168` 已把它钉成 ① 的子集，它不是第二权威。
3. 若将来必须回答旧的三选一：① 已完成；② 是 ① 的子集；③ 是唯一不增加维护成本的选项 ⇒ 仍选 ③。
4. 不建议的替代：把 ② 的常数并进 ①（会丢掉谓词面的独立校验）；按 731/424 改账本文本（违历史不改写）。

## 六、复核方式与边界

- 实际跑过的：`cd augmentor && python -m pytest`（全量，读数见第二节）。
- 只读核对：`wc -lc` + `sha256sum` 账本；Python 脚本按行号解析 Backlog A/B 表行与终局标记；`git status` / `git log` / `git show` 只读。
- 没有跑：前端测试、文档站构建、Rust 构建、远程部署；也没有单独重跑账本守卫族（全量门禁已包含它们）。
- 本报告是快照：账本 `c3c1e8bc…`。若另一子代理随后改了账本，数字以新版本为准。
