# t108 augmentor 契约中危修复（写面鉴权 / 分页封顶 / 脏边 / 状态分类 / 去重超时 / 血缘父指针）

> 五段式台账：改动 / 依据 / 验证 / 结果 / 遗留风险。

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t108（timeline tree-3cdad65818f4113b） |
| attempt | fcf46dd3-6d56-46e8-80e1-f433e25a5025 |
| 执行主体 | aug-owner（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | 提交前复核 `git rev-parse HEAD`（写本文件时 a72fc1e5c0a6a000d88c2dda380d6800f2a9df88） |
| 判定 | 六项全部 RED→GREEN；全量 pytest 11086 passed / 2 skipped；全量 web vitest EXIT 0；tsc / eslint EXIT 0 |

## §2 依据与范围

问题依据（t102 中危①②+中低三项，t144 验收卡逐条）：

1. `GET /api/visualize/{filename}` 名义读、实际在进程 CWD 落盘 PNG，且不挂写面鉴权。
2. `GET /api/versions/{id}/data?page_size=...` 对超大 page_size 不封顶（可要求全量切片），负数无判据。
3. `POST /api/system/dependency/edges` 接受未知端点、自环与重复对（DELETE 按对删全部类型 ⇒ 建边不去重会留下重复边）。
4. `/api/status` 在模型后端缺失/不可达/超时时 status 仍报 `ok`，读后端抛错只体现在 `model_available=false`，故障不可分类。
5. `_run_deduped` 后到者无超时等 leader 的 asyncio.Event，leader 卡死则所有后到请求永久挂住；复用产物用非原子 copyfile，半份文件可被消费。
6. 版本血缘父指针只在 VersionManager 内部，`GET /api/versions` 与详情看不到。

契约事实：响应形状由 `web/src/schemas/full-schemas.ts` + `tests/integration/test_api_openapi_contract.py` 锁定；写操作需 `X-API-Key`（未配置时只放行回环地址）。

写域：`augmentor/**` + `docs/projects/augmentor/03-API文档.md`（OpenAPI 文档同步，与 t1 同口径）。未触碰 `oa4rust/`、`laiyipao/`。

## §3 改动（按模块分组）

### 后端路由

- `api/routes/data.py:684-689`：visualize 从 `@router.get` 改 `@router.post` 并挂 `dependencies=[Depends(verify_api_key)]`（落盘即写面）。
- `api/routes/version.py:34`：`VersionInfo.parent_version: Optional[str] = None`；`:147`（列表与 `:246` 详情回填）。
- `api/routes/version.py:116`：`VersionDataResponse.effective_page_size: int = 0`；`:265-282`：`page_size` 只留 `minimum=0`，`effective_page_size = min(page_size, 1000) if page_size > 0 else 0`，切片、`page`、`total` 均按实际生效值。
- `api/routes/system_ops.py:966-976`：建边前先拒自环（`数据集不能依赖自己`）、未登记端点（`数据集不存在`）、同向重复对（`依赖边已存在`）。
- `api/routes/status.py:58`：`StatusResponse.model_state: Optional[str] = None`；`:115` 无后端 ⇒ `unconfigured`（仍 200）；`:121` 读后端异常 ⇒ `timeout` / `unreachable`（503）；`:125` 503 时 `status="degraded"`。
- `api/routes/augment.py:89`：`_INFLIGHT_WAIT_SECONDS = 300.0`；`:121` 超时回退自己跑；`:136-146` 复用产物改 `{output}.inflight.tmp` + `copyfile` + `replace`，`OSError` 回退自己跑。

### 后端测试（契约同步）

- visualize 方法面：`tests/integration/test_api_security.py`（白名单搬进 PROTECTED + 新测 `test_visualize_is_a_write_face_now`）、`test_api_openapi_contract.py`、`test_api_data_extended.py`、`test_api_data_500_branches.py`、`test_api_passthrough_branches.py`、`tests/unit/test_boundary_narrowing_l314.py`、`test_dataset_text_field_l274.py`。
- page_size：`test_api_version_middleware.py`（默认 0、分页 2、999999 → 封顶 1000 且回显、-1 → 400）。
- 建边：`tests/unit/test_dependency_write_entries_l338.py`（未知 / 自环 / 重复三支，tmp_path 注册表）。
- status：`test_contract_hardening_l333.py`、`test_api_status.py`（unconfigured 200 / timeout 503 degraded）、`test_api_openapi_contract.py` 键集。
- 去重：`tests/unit/test_augment_dedup_t98.py`（卡死 leader 不无限阻塞；拷贝失败回退且无半份）。
- parent_version：`test_api_version_middleware.py::test_list_and_detail_expose_parent_version`。
- 行号漂移重钉（守卫）：`tests/unit/test_comment_refs_a184.py` 引用的 `OPTIMIZATION_LOOP_2.md` 三处行号（A362/A407/A408）、`test_line_ref_content_audit_l342.py` 名册 94 → 97、`test_doc_line_refs_l79.py` 漂移档 130 → 133、`test_ts_contract_types_l237.py` 的改前形状复现锚点。
- 连带：`tests/unit/test_artifact_boundaries_l304.py`（GET → POST 四处）、`test_api_key_channel_l233.py`（门禁 31 → 32）、`tests/integration/test_api_openapi_contract.py:565`（详情键集加 `parent_version`）。

### 前端

- `web/src/services/api.ts:625`：visualizeData 改 `api.post`（t364 行号重钉，原 610）。
- `web/src/types/api.ts`：`VersionInfo.parent_version`、`VersionDataResponse.effective_page_size`、`StatusResponse.model_state`。
- `web/src/schemas/main-schemas.ts`、`full-schemas.ts`：同步三字段 + 六处 `文件:行号` 锚点重钉。
- `web/src/pages/Settings.tsx:578`：门禁影响面 31 → 32。
- 测试：`api.test.ts`（visualize 走 post、响应按 verb 各自排队）、`main-schemas.conformance.test.ts`（字段名册 + 总数 437 → 441）、`Settings.test.tsx:426`。

### 文档

- `docs/projects/augmentor/03-API文档.md:54`：visualize 改 POST（需 API Key）；`:250`：page_size 超上限截断由 `effective_page_size` 回显。
- `augmentor/OPTIMIZATION_LOOP_2.md`：A362/A407/A408 三处行号跟到现量。

## §4 验证

单项 RED → GREEN（每条先证明旧码红、再证明新码绿）：

| # | 项 | RED | GREEN |
|---|---|---|---|
| ① | visualize 鉴权 | `test_visualize_is_a_write_face_now`：改前无键 POST 回 200 | security 族 75 passed |
| ② | page_size | 999999 请求改前不封顶 | `test_api_version_middleware.py` 15 passed |
| ③ | 建边校验 | 三支改前均 200 | 依赖族 58 passed |
| ④ | status 分类 | 改前 503 时 status 仍 ok | status 族全绿 |
| ⑤ | 去重超时/原子 | 两支改前挂死 / 留半份 | `test_augment_dedup_t98.py` 9 passed |
| ⑥ | parent_version | 改前键不存在 | 15 passed |

全量与契约：

- 全量 pytest：**11086 passed / 2 skipped**（EXIT 0，单进程，653.72s）。
- 全量 web vitest：**EXIT 0**；定向 226 passed（api / conformance / Analysis）+ Settings 19 passed。
- `npx tsc --noEmit`：EXIT 0；`npx eslint . --max-warnings 0`：EXIT 0。
- OpenAPI 契约族：`test_api_openapi_contract.py` 175 passed。
- 守卫族：a184 / l79 / l342 / l237 四文件 88 passed。

## §5 遗留风险

1. **仓库内注册表残留（既有问题，非本 diff 引入）**：全量测试会向 `augmentor/data/.dependency_registry/` 写 `datasets.json`（`system_ops.py:522` 的缺省路径），下一轮 `test_dependency_registry_lock_l290.py` 的 teardown 会因 `rglob` 命中而报错（本轮已删除该残留并复跑 17 passed）。我的新测试全部走 `tmp_path`，实测跑完不产生该文件。
2. **建边去重只在 API 路由层**：SDK/CLI 直接调 `DependencyManager.add_dependency` 仍可造重复边（manager 既有行为被大量测试依赖，未改）。
3. **`_run_deduped` 超时后**：后到者自己跑增强，可能与卡住的 leader 并行，属有意的可用性取舍（300s 常量，测试可 monkeypatch）。
4. **page_size 超大时**：`page_size` 回显请求原值、`effective_page_size` 为实际切片值，调用方需读后者。
5. **`parent_version` 仅暴露在 API**：版本管理页面尚未渲染，属后续 UI 项。
6. **`model_state` 只区分 TimeoutError 与其他异常**：其他异常一律 `unreachable`，未细分连接拒绝/鉴权失败。
