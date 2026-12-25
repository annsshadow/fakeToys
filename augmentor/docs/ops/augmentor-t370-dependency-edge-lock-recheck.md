# augmentor t370 依赖边并发重复 F5 收口（锁内重查 + 并发用例）

任务：t370（api-contract-audit）· 来源 t351 F5（P2）· 范围仅 augmentor/ · 不碰前端与其他项目

## 1 改动内容

- `augmentor/augmentor/dependency.py:232-289`：`DependencyManager.add_dependency` 新增只关键字参数
  `*, validate_graph: bool = False`。在既有 `with path_lock(self._registry_path)` 临界区内，
  除重读依赖账外，当 `validate_graph=True` 时再重读登记账并按「自环 → 端点存在 → 同向重复」
  复检，抛出与旧路由逐字一致的 `DataValidationError`（`数据集不能依赖自己: ...` /
  `数据集不存在: ...` / `依赖边已存在: ... -> ...`），之后才追加与写回。
  SDK 既有调用默认 `False`，保留其宽松语义（多个测试构造不同 `dependency_type` 的同向边）。
- `augmentor/api/routes/system_ops.py:948-976`：`dependency_add_edge` 删除锁外预检，改调
  `manager.add_dependency(..., validate_graph=True).to_dict()`；鉴权依赖、response_model、
  错误收敛（`to_http_error` 把 `DataValidationError` 映成 400 + 原文）均不变。
- 新增测试：
  - `augmentor/tests/integration/test_dependency_edge_concurrency_t370.py`：栅栏让两支 POST
    都跑完路由面预检、再同时进入写临界区，断言恰好一次 200 / 一次 400「依赖边已存在」
    且盘上只留 1 条。
  - `augmentor/tests/unit/test_dependency_lock_recheck_t370.py`：模拟另一写者在锁内重载
    前刚落盘同向边 / 刚注销端点，验证 `validate_graph=True` 读权威账而非旧快照。

## 2 参考依据

- t351 F5：`api/routes/system_ops.py` 旧 948-985 在 `path_lock` 外读
  `get_dataset` / `get_dependencies` 快照；`augmentor/dependency.py` 旧 232-274 在锁内只做
  「重读依赖账 → 追加 → 写回」，不重查三类判决 ⇒ 两支并发请求可各自 200 并写出重复边。
- `Augmentor.atomic_write.path_lock`（`augmentor/atomic_write.py:420`）：按注册表目录取跨进程
  可重入文件锁，故把三类判决收进同一把锁既覆盖线程并发，也覆盖多 worker 交错。
- L290 / A396：`register_dataset` 与 `remove_dependency` 已采用同锁「重读 → 改 → 写回」，
  本轮沿用同一形状。
- t108：`tests/unit/test_dependency_write_entries_l338.py:96-132` 钉死三类 400 文案与按
  `(source, target)` 对去重语义。
- `api/deps.py:587-589`：`CLIENT_FAULT_TYPES` 含 `DataValidationError` ⇒ 400 + `str(exc)`。

## 3 验证方式

- RED（修复前，仅新并发用例）：
  `cd augmentor && python -m pytest tests/integration/test_dependency_edge_concurrency_t370.py --no-cov -q`
  ⇒ `[(200, '{"edge":...derived...}'), (200, '{"edge":...merged...}')]`，
  断言 `[200, 400]` 失败，稳定复现两条同向重复边。
- GREEN（修复后，定向全覆盖）：
  ```
  cd augmentor && python -m pytest \
    tests/integration/test_dependency_edge_concurrency_t370.py \
    tests/unit/test_dependency_lock_recheck_t370.py \
    tests/unit/test_dependency_write_entries_l338.py \
    tests/unit/test_dependency_route_error_paths_t40.py \
    tests/integration/test_dependency_registry_lock_l290.py \
    tests/unit/test_dependency.py \
    tests/unit/test_closed_list_knobs_l199.py \
    tests/unit/test_doc_line_refs_l79.py \
    tests/unit/test_api_doc_endpoint_coverage_l210.py \
    tests/integration/test_api_openapi_contract.py --no-cov -q
  ```

## 4 实际结果

- RED：1 failed（并发两 POST 全 200 + 重复边）；GREEN：**344 passed**（含文档行引用守卫与
  OpenAPI 契约守卫），无 skipped。
- 中途修正一处测试夹具缺陷：`test_duplicate_appearing_in_lock_is_rejected` 初版只在内存
  伪造另一写者的边，新 manager 从盘上读到 0 条而红；改为用 `atomic_write_json` 同步落盘后
  3/3 新用例通过（产品代码未因此改动）。

## 5 遗留风险

- `validate_graph` 为只关键字默认 `False` 的 opt-in：SDK `add_dependency` 直调仍允许同向多边
  与悬空端点，只有 HTTP 建边入口走严格复检；这是为兼容既有 SDK 测试与图构造用例刻意保留。
- 锁内复检发生在 `dependency_type` 校验之后：若请求同时含非法 `dependency_type` 与自环，
  先报 `dependency_type` 非法（旧路由先报自环）；单独任一错误文案均一致。
- `path_lock` 跨进程同机共享；跨主机多实例部署下文件锁不跨网络，仍需外部串行化。
- 仅跑定向 pytest（--no-cov 避开子集覆盖率门），未跑全量后端、未跑 Docker / 浏览器。
