# t528 台账：依赖注册表坏形状致六端点全挂

来源：t516 只读巡检的发现（已向 captain 汇报，captain 派生本任务）。

## 1. 改动

- `augmentor/augmentor/dependency.py`：
  - `_load_file` 捕获 `json.JSONDecodeError` → `DataValidationError`，文案点名文件与行列
    （`依赖注册表文件 datasets.json 不是合法 JSON（第 N 行第 M 列）`）。改前裸抛，
    六条 `/api/system/dependency/*` 端点（每支请求都新建 `DependencyManager`）一并五百。
  - `_load_dependencies`：顶层必须是数组、每条必须是对象；`Dependency(**dep)` 的
    `TypeError` 收敛为点名「第几条」的 `DataValidationError`。
  - `_load_datasets`：顶层必须是对象；条目必须是对象（删掉旧的 `else v` 兜底——
    非对象条目留着只会在更深处炸成 `AttributeError`）；未知字段忽略并记
    `logger.warning`（向前兼容新版 SDK 多写的格）；缺必填字段点名条目 id。
  - `from dataclasses import fields`（已知字段集从 `DatasetInfo` 现算，不手抄）。
- 新增 `augmentor/tests/unit/test_dependency_registry_shape_t528.py`（7 支）：
  4 种坏形状逐一点名、未知字段向前兼容（warning + 条目可用）、
  端点级 `GET /api/system/dependency/datasets` 与 `DELETE …/datasets/{id}` 都回点名文件的 400。
- `augmentor/OPTIMIZATION_LOOP_2.md` 一处行引用重钉：`augmentor/dependency.py:174-176`
  （`register_dataset` 的跨度；本次插行把它从旧跨度顶到这里，a184 当场红，按现量重钉）。

## 2. 依据

- t516 巡检实测四种坏形状的 HTTP 出口：坏 JSON → 400 但不点名文件；
  顶层数组 → `AttributeError` → 500 固定文案；条目缺字段 → `TypeError` → 500；
  `dependencies.json` 未知字段 → `TypeError` → 500。
- 这不是假想输入：仓库自己的 A90 记录（`OPTIMIZATION_LOOP.md` 里 A90 那一行）写明
  `dependencies.json` 只能由 SDK 或**手写注册表**触达。
- 改前既有 7 个触及注册表的测试（round68、l290、t204、l249、l232、t370、a184）
  无一钉内容损坏 ⇒ 先写守卫再修（RED 见 §3）。

## 3. 验证

- RED（HEAD 的 `dependency.py` + 新用例）：`python -m pytest tests/unit/test_dependency_registry_shape_t528.py -q --no-cov`
  → **7 failed**（1.36s）；跑完把新实现换回，sha256 前后一致（`f46f60cccfda…`）。
- GREEN：同命令 → **7 passed**。
- 定向回归（新用例 + round68 + l290 + t204 + l232 + t370 + t40 + l338）：
  `88 passed / 1 warning`（46.37s）。
- 文档引用棘轮 `test_comment_refs_a184.py` / `test_doc_line_refs_l79.py` / `test_line_ref_content_audit_l342.py`：
  改后 a184 **3 failed**（dead_path 指向 t466 台账、scratch pair 现量 1481 = 2 + 1479 对常数 1474、
  注入能力用例受前两者牵连）；把 `dependency.py` 临时换回 HEAD 实跑**同样 3 failed**
  ⇒ 全部是既有语料漂移，非本任务引入。本任务自己的 dead_anchor
  （`OPTIMIZATION_LOOP_2.md` 里那处 `register_dataset` 引用）已随 §1 重钉清零。l79 / l342 全绿。
- 注：新测试与台账里反引号写的注册表工件名给 scratch 语料合计 +8（终态现量 1485 = 2 + 1483；
  其中另有 +3 来自 t506 之后其他成员的台账增长）。常数未重钉——沿用 t506 先例：
  他人语料增长只记录、不擅自改棘轮。

## 4. 结果

- 提交 A：`a024a3c4e`（`fix(augmentor): t528 …`，3 文件 +207/−14：实现、守卫、一处行引用重钉）。
- 提交 B：本台账。
- 仅 augmentor/ 内改动；共享工作树里其它项目的改动未触碰、未暂存。

## 5. 遗留风险

- 未知字段被忽略（只有 warning）：若把可选字段拼错（`tags` → `tag`），会被静默丢弃。
  必填字段拼错仍会点名报错，这条取舍是为向前兼容新版 SDK 的写入。
- `dependencies.json` 的未知字段仍是 400（与 `datasets.json` 不同）：列表条目更可能是手滑，
  文案里带字段名，修得动。
- 注册表文件不是合法 UTF-8 时 `open(…, encoding='utf-8')` 仍抛 `UnicodeDecodeError`（500）；
  本轮只按任务列出的四种坏形状收敛，这一格未测未修。
- 坏注册表仍无「重建 / 迁移」入口（产品决策未拍，t516 时已注明）。
