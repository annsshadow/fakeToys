# 03 · API 文档

> **现量复核**：依据 `augmentor/api/main.py`（16 个 router + 内联 `GET /api/health`；13 个 OpenAPI tag，见 `main.py:106-120`）、`augmentor/api/routes/*.py`（83 个 `@router` 装饰器，其中 `metrics` 的 1 个 `include_in_schema=False` 不进 OpenAPI）、`augmentor/augmentor/__init__.py:24`（版本 3.0.0）、`augmentor/tests/unit/test_api_endpoint_consumption_l224.py:580,581,605`（83 操作 / 78 路径 / 83 前端调用形状）。**本册是端点分组与逐条契约的唯一权威**；其他文档不再复制端点表。

REST API 由 FastAPI 提供，监听地址与静态目录取自配置的 `web` 节（出厂默认回环 `127.0.0.1:8000`，生产地址由部署环境注入）。交互文档在 `/docs`。

```bash
cd augmentor
python api/main.py                                    # 读配置：web.host / web.port / web.static_dir
uvicorn api.main:app --host 127.0.0.1 --port 8000     # 命令行参数优先于配置
```

## 通用约定

| 项目 | 说明 |
|------|------|
| Base URL | `http://<host>:<port>`（占位符，真值由部署注入） |
| 请求 / 响应体 | `Content-Type: application/json`（上传除外）；响应统一 JSON |
| 响应头 | 每个响应带 `X-Process-Time`（秒，浮点） |
| 文件参数 | `input_file` / `filename` 是服务端白名单路径，非 URL |
| 认证 | 写操作依赖 `verify_api_key`（401）；路径越界返回 403 |
| 版本 | `GET /api/health` 返回 `status: "ok"` 与 `__version__ = 3.0.0` |

### 路径白名单

服务端只打开 `web.data_roots` 内路径，出厂默认进程工作目录下的 `data/`。列表（`/api/data/list`）、读取、写盘共用同一白名单；`all_files=true` 仅放宽文件名过滤，不放宽目录范围。变量注入见 [10-部署指南.md](10-部署指南.md) 的「环境变量（唯一权威）」。

### 端点总量

| 指标 | 数值 | 来源 |
|------|------|------|
| 操作数 | **83** | 82 个 router 端点 + 1 个内联 `GET /api/health` |
| 真实路径 | **78** | 下方逐端点表共 78 个唯一路径 |
| OpenAPI tag | **13** | `main.py:106-120` |
| router 文件 | 16 | `api/routes/` 下 16 个模块；`routes/__init__.py` 只导出 14 个（缺 `language` 与 `metrics`，二者由 `main.py:36` 起的 from-import 导入） |
| 前端调用形状 | 83 | 同路径不同封装形态，故大于路径数 |

## 端点总览（共 83 个端点，78 个路径）

> 现量（共 83 个）：下表逐条列出全部端点。

> 共 **83** 个端点，逐个列在下表。字段取值为 JSON 字面量时写作 `null` / `true` / `false`（不是字段名）。

> 同一路径多方法分别列出（如 `/api/config` 的 GET/POST、`/api/system/dependency/edges` 的 POST/DELETE），因此操作 83、唯一路径 78。表中竖线已转义。

| tag | 方法 | 路径 | 摘要 |
|-----|------|------|------|
| data | GET | `/api/data/list` | 列出数据文件 |
| data | GET | `/api/data/load/{filename}` | 分页加载数据 |
| data | PUT | `/api/data/update/{filename}` | 更新单条数据 |
| data | DELETE | `/api/data/delete/{filename}` | 删除单条数据 |
| data | POST | `/api/data/upload` | 上传数据文件 |
| data | GET | `/api/analyze/{filename}` | 分析数据集 |
| data | POST | `/api/visualize/{filename}` | 生成可视化图表（落盘，需 API Key） |
| data | GET | `/api/demo/data` | 内置演示数据集 |
| dataset | POST | `/api/dataset/stats` | 数据集统计（字段：`content_statistics` / `dataset_name`） |
| dataset | POST | `/api/dataset/validate` | 数据集验证（字段：`error_count` / `input_file`） |
| dataset | POST | `/api/dataset/search` | 数据集搜索（字段：`applied_filters` / `fields`） |
| dataset | POST | `/api/dataset/compare` | 数据集对比（字段：`dataset_a` / `dataset_b`） |
| dataset | POST | `/api/dataset/features` | 字段特征检测（字段：`coverage` / `description`） |
| dataset | POST | `/api/dataset/auto-config` | 自动配置推荐（字段：`dedup_threshold` / `input_file`） |
| dataset | POST | `/api/dataset/impact` | 增强前后影响评估（字段：`after` / `after_file` / `duplicate_rate` / `unique_instructions`）。**`unique_instructions` 这个键名是既成契约，但它数的是「所选字段（`text_field`，默认 `instruction`）的唯一值数」而不是「指令数」** —— 换 `text_field` 就是换被数的那一样东西，而键名没跟着改（A284 / L227 只做了前端侧的诚实化：页面标签改成「唯一值数（按所选字段）」，键名本身未动 ⇒ 改它是破坏性变更，本轮按「只改文档口径」处置）。`duplicate_rate` 是**增强后**的重复率；语义分数在 `semantic_evaluated=false` 时不参与（API 面拿不到原始问题）。`text_field` 空串 / 纯空白 / 那两份数据里根本没有这一列都回 400，detail 带首条实际字段（L238 / A321，与健康门禁、批量翻译共引 `validation.require_item_field`）；空串这一档的措辞从「没有任何一条含字段 ''」改成「`text_field` 不能是空字符串」——同一个 400，但后者说的是真凶。 |
| dataset | POST | `/api/dataset/evaluate` | 生成文本指标评估（字段：`details` / `generated_field`） |
| dataset | POST | `/api/dataset/convert` | 格式转换（字段：`input_count` / `input_file` / `encoding`） |
| dataset | POST | `/api/dataset/merge` | 合并数据集（字段：`dedup_threshold` / `deduplicate`） |
| dataset | POST | `/api/dataset/sample` | 数据集采样（字段：`input_count` / `input_file`） |
| dataset | POST | `/api/dataset/split` | 分割数据集（字段：`input_file` / `output_dir` / `write_json_file`） |
| dataset | POST | `/api/dataset/aggregate` | 多源聚合 **写盘变换类**：**偏了本组「只回写到哪、写了多少」那条口径**：响应里 `conflicts` 是**明细整份**（每项 `{key, values, sources, same_source}`），而且端点手拼回执、没调 `AggregationResult.to_dict()` ⇒ 两份键集各自漂（`total_count` 改名 `aggregated_count`、`conflict_count` 只在线上缺席、`output_file` 只在线上有）。`target_size` **只对 `weighted` 生效**，配其余三支完全空转（实测填 1 配 union 仍交全量，A294）；**省略不是 400**——实测 200，走 `DEFAULT_TARGET_SIZE = 100`，够不着就交全量（旧文案那句「省略会 400」与端点行为不符，L230 按实测订正）。`consistent` 连同源自比也算冲突，且冲突条目整份不落盘；**自 L319 起每条冲突带一格 `same_source`**（`true` = 分歧在**同一个来源内部**——同一份文件里同问不同答，`false` = 跨来源分歧），所以「产物为空」这件事在回执里说得清是哪一种（A297）。（并补 `key_fields` / `value_fields` / `random_state` 三档旋钮、冲突明细截断 20 条与 `conflicts_truncated` 回执）。 |
| dataset | POST | `/api/dataset/rag` | 转换为 RAG 格式 **写盘变换类**：`format` 省略时落 `config.rag.default_format`（出厂默认 **`llamaindex`**，`augmentor/config.py:545`），响应里的 `format` 是**生效值**（L214）。**第三个兜底档自 L318 起引 `augmentor.rag.DEFAULT_RAG_FORMAT`**（与形参默认、与配置出厂值三者逐字相等，由守卫钉住）——原先那一档硬写的是 `langchain`，只在配置被设成空串时才轮得到它，而真轮到的产物形状与文档承诺的不一样（A295 已收口）。请求里**多送** `chunk_size` / `chunk_overlap` 一律静默忽略——两个切块旋钮**只从服务端配置读**（`config.rag.chunk_size` / `config.rag.chunk_overlap`），请求侧送它们**不生效**（A295 修法③：文档写明只读，而不是接进请求模型）。（`input_count` 是写入条数；格式清单见 `GET /api/export/formats`）。 |
| dataset | POST | `/api/dataset/language-profile` | 语言分布画像（字段：`default_target_lang` / `distribution`） |
| dataset | POST | `/api/dataset/translate` | 批量翻译数据集（字段：`batch_size` / `batches`） |
| dataset | POST | `/api/dataset/semantic-search` | 语义相似检索（字段：`backend` / `collection`） |
| dataset | GET | `/api/dataset/vector-status` | 向量库状态（字段：`collection` / `dimension` / `backend`） |
| augment | POST | `/api/augment/start` | 启动增强任务 |
| augment | GET | `/api/augment/report/{task_id}` | 获取增强任务报告（含失败明细） |
| augment | DELETE | `/api/augment/checkpoints/{task_id}` | 删除断点（从头重跑） |
| augment | GET | `/api/augment/progress` | 获取增强进度 |
| augment | GET | `/api/augment/checkpoints` | 列出断点 |
| quality | POST | `/api/quality/evaluate` | 质量评分 |
| quality | POST | `/api/quality/dedup` | 智能去重 |
| quality | POST | `/api/quality/report` | 生成质量报告 |
| quality | POST | `/api/quality/clean` | 数据清洗 |
| quality | POST | `/api/quality/annotate` | 自动标注 |
| quality | POST | `/api/quality/benchmark` | 运行数据质量基准 |
| quality | POST | `/api/quality/outliers` | 长度离群点检测 |
| quality | POST | `/api/quality/profiling` | 数据集画像 |
| quality | POST | `/api/quality/health-gate` | 健康度评分 + 质量门禁 |
| export | POST | `/api/data/export` | 导出数据 |
| export | POST | `/api/export/batch` | 批量导出多个数据集 |
| export | POST | `/api/export/preview` | 预览导出格式转换结果 |
| export | GET | `/api/export/formats` | 列出支持的导出格式 |
| version | GET | `/api/versions` | 列出所有版本 |
| version | POST | `/api/versions/create` | 创建新版本 |
| version | POST | `/api/versions/diff` | 对比两个版本 |
| version | GET | `/api/versions/history` | 获取版本操作历史 |
| version | GET | `/api/versions/{version_id}` | 获取版本信息 |
| version | GET | `/api/versions/{version_id}/data` | 获取版本数据 |
| version | POST | `/api/versions/{version_id}/rollback` | 回滚到指定版本 |
| version | DELETE | `/api/versions/{version_id}` | 删除版本 |
| config | GET | `/api/config` | 获取配置 |
| config | POST | `/api/config` | 更新配置 |
| config | GET | `/api/models` | 列出可用模型 |
| multimodal | POST | `/api/multimodal/process` | 处理单条多模态数据 |
| multimodal | POST | `/api/multimodal/scan` | 扫描目录并处理多模态文件 |
| multimodal | GET | `/api/multimodal/formats` | 列出支持的多模态格式 |
| privacy | POST | `/api/privacy/sanitize` | PII 脱敏 |
| privacy | GET | `/api/privacy/patterns` | PII 模式清单 |
| leakage | POST | `/api/leakage/check` | 训练/测试集泄漏检测 |
| audit | POST | `/api/audit` | 数据集就绪审计 |
| status | GET | `/api/status` | 服务综合状态 |
| status | GET | `/api/health` | 健康检查（内联，版本与存活） |
| status | POST | `/api/cache/response/clear` | 清空磁盘响应缓存（需 `verify_api_key`；返回 `cleared` 条数，未启用缓存时 `success=true`/`cleared=0`） |
| system | GET | `/api/system/dependencies` | 可选依赖诊断（字段：`all_required_present` / `available_count`） |
| system | POST | `/api/system/validate-config` | 校验配置文件（只读）。**判决只由 `errors` 那一档决定**：`errors` 非空 ⇒ `is_valid: false`，`errors` 为空 ⇒ `is_valid: true`；**`warnings` 与 `info` 两档不参与判决** —— 出厂那份配置实测 `is_valid: true` 却带着 5 条「环境变量未设置: …_API_KEY」的警告（A318 / L234）⇒ `is_valid` 不等于「没有问题清单」。**不传 `path` 时校验服务自己的 `config.yaml`**；显式传 `path` 仍按数据白名单校验（越界 403）。**不挂 `verify_api_key`**：服务端设了 `AUGMENTOR_API_KEY` 时它照样 200（实测，它是 POST 但只读，门禁只看写操作）；`line` 三档实测恒为 `null`，页面不按行号排序。 |
| system | POST | `/api/system/monitor` | 质量监控快照（字段：`alert_id` / `alert_type`） |
| system | POST | `/api/system/auto-test` | 运行数据集自动化测试（字段：`description` / `execution_time_ms`） |
| system | POST | `/api/system/migrate` | 迁移数据集结构（字段：`errors` / `failed_items`） |
| system | POST | `/api/system/stream` | 流式处理数据集（字段：`input_file` / `operation` / `chunk_size`） |
| system | GET | `/api/system/dependency/datasets` | 已登记数据集列表（字段：`created_at` / `dataset_id`） |
| system | POST | `/api/system/dependency/datasets` | 登记数据集（字段：`created_at` / `dataset_id`） |
| system | GET | `/api/system/dependency/graph` | 数据集依赖图与校验问题（字段：`edges` / `issues`） |
| system | GET | `/api/system/backups` | 列出备份（字段：`backup_dir` / `backup_id`） |
| system | POST | `/api/system/backups` | 创建备份（回执八键（`backup_id` / `timestamp` / `source_path` / `backup_path` / `item_count` / `file_size` / `checksum` / `name`），两条路径都是**服务端绝对路径**。`name` 那一格是**调用方自己起的那个名字**（**A335 / L329** 加的）：给了 `name` 就是它，没给就是 `null`（那时 `backup_id` 是服务端编的 `backup_<YYYYmmdd_HHMMSS>`）⇒ 从 `backup_id` 看不出「这个 id 是我起的还是服务端编的」，这一格把那件事说清（**它不参与寻址**：`restore` / `delete` 仍只认 `backup_id`）。**L329 之前写出的索引行没有这一格** ⇒ 读出来是 `null`（语义是「当时没被记下来」），不是缺键。`name` 省略**或给空串**都生成 `backup_<YYYYmmdd_HHMMSS>`（秒级；它和回执 `timestamp` 自 **L250** 起来自**同一次** `datetime.now()`，改前是两次调用、跨秒时对不上，A303 已收）。同名再创建**覆盖磁盘那一份**，索引里那一行也跟着更新成新读数 ⇒ 行数与磁盘份数一致（**A298 已于 L250 收成 ①**）；未做的是 ②「让 `backup_id` 真的唯一」，所以同一秒内的两只**匿名**备份仍共享 id、只留一份，那一格由 `tests/unit/test_backup_index_collapse_l250.py` 当场钉住。`name` 必须是**一个可用的 URL 路径段**：带 `/` 或反斜杠、`.`/`..`、`#`/`?`、控制字符、尾随点或空白、超 255 字符一律 **400**（**A366 / L277** 收的那一格：改前 `sub/deep` 实测 **200**，文件落 `.backups/sub/deep.json`、索引与清单里都有这一行，而 `DELETE /api/system/backups/{backup_id}` 与 `…/restore` 的 `{backup_id}` 只匹配 `[^/]+`，percent 编码也救不回来 ⇒ 四档全 **404**，那份备份谁都动不了——建得出来却寻不了址；含 `#` 的名字坏在**另一维**：段形状合法，但裸插值的客户端把 `#` 之后当 fragment 丢掉，实测 restore **405** / delete **404**，只有 `frag%23ment` 寻得着，所以出生时一并拒，前端两只入口自 L277 起改走 `encodeURIComponent` 好让**存量**含 `#` 的备份仍可寻址）。落在根内且形状合法的名字照旧放行，判决只问名字不问落点；`path_lands_within` 那道旧闸保留当第二线，`../../escaped` 现在由新闸先点名（同是 400，文案换成「不能含路径分隔符」）。 —— L231 补的门只判「写出根外」，本轮把它收成「单段可寻址」。源文件不存在 404「文件不存在」。本族三只写操作都挂 `verify_api_key`，`web/src` 自 L233 起由请求拦截器送 `X-API-Key`，key 在「配置管理 → 写操作鉴权」卡上存 ⇒ 设了 key 而浏览器里没存（或存的不一致）就一律 401（A302 已收）。SDK 侧的 `clean_old_backups` / `verify_backup_integrity` 自 **L243** 起有 HTTP 入口（A300 已收），见下面 `…/cleanup` 与 `…/verify` 两行。 错误档 **400 / 401 / 403 / 404** 自 **L252** 起写进 `responses`，每一档都由一个真请求实测过。（`name` 不参与寻址，删除与恢复只认 `backup_id`；`encodeURIComponent` 只救存量含 `#` 的名字）。 |
| system | POST | `/api/system/backups/{backup_id}/restore` | 恢复备份（字段：`backup_dir` / `backup_id` / `output_path`） |
| system | DELETE | `/api/system/backups/{backup_id}` | 删除备份（字段：`backup_dir` / `backup_id`） |
| system | GET | `/api/system/backups/verify` | 校验备份完整性（字段：`backup_dir` / `backup_id`） |
| system | POST | `/api/system/backups/cleanup` | 清理旧备份（字段：`backup_dir` / `deleted_count`） |
| system | DELETE | `/api/system/dependency/datasets/{dataset_id}` | 注销数据集（字段：`dataset_id` / `deleted`） |
| system | POST | `/api/system/dependency/edges` | 建立数据集依赖边（字段：`dependency_type` / `description`） |
| system | DELETE | `/api/system/dependency/edges` | 删除数据集依赖边（字段：`deleted` / `source_dataset` / `target_dataset`；幂等，无边时 `deleted=false`） |


## 详述补充（dataset / system）

以下四行是对应端点的详述分格：这里把端点的写盘类别与字段口径单独说清，避免与总览摘要混为一谈。

| tag | 方法 | 路径 | 说明 | 人读字段提示 |
|-----|------|------|------|--------------|
| dataset | POST | `/api/dataset/aggregate` | 多源聚合 | 多源聚合 **写盘变换类**，`conflicts` 明细逐条给出，且回执与 `AggregationResult.to_dict()` 两份键集各自漂；字段口径见总览表同行。 |
| dataset | POST | `/api/dataset/rag` | 转换为 RAG 格式 | 转换为 RAG 格式 **写盘变换类**，`format` 取生效值、省略时落出厂默认；字段口径见总览表同行。 |
| system | POST | `/api/system/validate-config` | 校验配置文件 | 校验配置文件（只读），`warnings` / `info` 不参与判决；字段口径见总览表同行。 |
| system | POST | `/api/system/backups` | 创建备份 | 创建备份，回执八键含 `name`，`name` 不参与寻址；字段口径见总览表同行。 |


## 端点分组计数（逐 router）

| router 模块 | OpenAPI tag | 端点数 |
|-------------|-------------|-------:|
| `audit` | audit | 1 |
| `augment` | augment | 5 |
| `config` | config | 3 |
| `data` | data | 8 |
| `dataset_tools` | dataset | 14 |
| `export` | export | 4 |
| `language` | dataset | 2 |
| `leakage` | leakage | 1 |
| `multimodal` | multimodal | 3 |
| `privacy` | privacy | 2 |
| `quality` | quality | 9 |
| `status` | status | 2 |
| `system_ops` | system | 18 |
| `vector` | dataset | 2 |
| `version` | version | 8 |
| 内联 health | status | 1 |
| **合计** | 13 tag | **83** |

旧补记里 system 运维面与 dataset 数据集工具的计数均为过时值，已按本表的 18 与 14（`dataset_tools`）+ 2（`language`）+ 2（`vector`）纠正；不要再把旧表搬回来。

> 第 16 个模块 `metrics` 只有 `GET /metrics`（`include_in_schema=False`）：运维出口，不进 OpenAPI 计数，也不在上表内。

### tag 计数分组（共 13 个 OpenAPI tag，按操作数列示）

下表按 OpenAPI tag 汇总操作数；与 `app.openapi()` 的 tag 现量一致，与上面的 router 表按模块拆分口径不同（dataset 由 3 个 router 合计 18，status 含内联 health 与清空缓存共 3）。

### audit（1）

审计：`POST /api/audit`。

### augment（5）

启动 / 进度 / 断点列表 / 删除断点 / 报告。

### config（3）

配置读写与模型清单。

### data（8）

列表 / 分页加载 / 更新删除 / 上传 / 分析 / 可视化 / 演示数据。

### dataset（18）

数据集工具 / 语言画像 / 向量三组共 18 个操作。

### export（4）

导出 / 批量 / 预览 / 格式清单。

### leakage（1）

训练 / 测试集泄漏检测。

### multimodal（3）

多模态处理 / 扫描 / 格式清单。

### privacy（2）

PII 脱敏 / 模式清单。

### quality（9）

评分 / 去重 / 报告 / 清洗 / 标注 / 基准 / 离群点 / 画像 / 健康门禁。

### status（3）

服务状态与内联健康检查。

### system（18）

运维面 18 个操作（含依赖、注册表、备份等）。

### version（8）

版本列表 / 创建 / diff / 历史 / 详情 / 分页 / 回滚 / 删除。

| tag | 操作数 |
|-----|-------:|
| audit | 1 |
| augment | 5 |
| config | 3 |
| data | 8 |
| dataset | 18 |
| export | 4 |
| leakage | 1 |
| multimodal | 3 |
| privacy | 2 |
| quality | 9 |
| status | 3 |
| system | 18 |
| version | 8 |

## 分组契约要点

- **data（8）**：列表 / 分页加载 / 单条更新删除 / 上传 / 分析 / 可视化 / 演示数据。`page` / `page_size` 在入口判界后用于切片。
- **dataset（18 操作 = dataset_tools 14 + language 2 + vector 2）**：统计、验证、搜索、对比、特征、自动配置、影响、评估、格式转换、合并、采样、分割、聚合、RAG、语言画像、翻译、语义检索、向量状态。写盘变换类只回目标路径与写入条数；翻译需 `multilingual.enabled = true`。
- **augment（5）**：启动 / 进度 / 断点列表 / 删除断点 / 报告。报告含 `errors` 失败明细（条目下标、异常类型、预览）。
- **quality（9）**：评分、去重、报告、清洗、标注、基准、离群点、画像、健康门禁。质量 / 去重阈值均 0.0–1.0；`QualityMonitor` 的告警线为 completeness 0.7 / diversity 0.4 / consistency 0.7（取自 `_setup_default_thresholds()` 的 `alert_below`，与前端卡片同口径）。
- **export（4）**：导出 / 批量 / 预览 / 格式清单。格式共 13 种（`augmentor/augmentor/export_enhanced.py:29-60`），`GET /api/export/formats` 给的是能力全集，不等于 `config.export.formats` 策略清单。示例响应：`{"formats": ["json", "jsonl", "csv", "tsv", "alpaca", "sharegpt", "chatml", "llama_factory", "vicuna", "belle", "openai", "huggingface", "raw"]}`（以 `ExportFormat` 枚举为准）。
- **version（8）**：列表 / 创建 / diff / 历史 / 详情 / 分页数据 / 回滚 / 删除。`page_size=0` 表示全量（兼容旧客户端）；超过上限 1000 时截断并在 `effective_page_size` 回显实际生效值（负数 400）。
- **config（3）**：配置读写与模型清单。模型 type 五类：`baidu / openai / ollama / claude / gemini`（`augmentor/config.py:92`）。
- **system（18）**：依赖诊断、配置校验、监控、自测、迁移、流式处理、依赖注册表（登记 / 列表 / 图 / 注销 / 建边 / 删边）、备份（列出 / 创建 / 恢复 / 删除 / 校验 / 清理）。注销数据集、建边与删边三条均已计入，与总表 83 行一致。
- **multimodal（3）/ privacy（2）/ leakage（1）/ audit（1）/ status（3，含 health 与清空响应缓存）**：各自对应多模态处理与格式、PII 脱敏与模式、训练 / 测试泄漏检测、就绪审计、综合状态与内联健康检查及响应缓存清空。

### 错误语义（三档）

**A280 / L315**：本仓的错误体按**三档**分（逐处实测、逐处处置；三扇门口共 45 处，逐文件逐站点见账本 L315 块）：

| 档 | 什么时候 | 响应体 |
| --- | --- | --- |
| **400** | **域判决**：SDK 抛出具名的域异常（`DataValidationError` 家族，以及按具名类型点名的窄口）—— 那是**调用方自己那份数据或那个参数**的错 | `{"detail": "<那句可行动的判决>"}`（原文照回） |
| **404** | **资源不存在**：那个文件/资源没有（读操作查存在性）；**越界落点是 403**，不是 404 | `{"detail": "文件不存在"}` 那一类固定文案 |
| **500** | 其余一切：内部故障（服务端配置坏了、写边 `OSError`、第三方库炸了……） | `{"detail": "服务器内部错误，详情见服务端日志"}` —— **固定文案，内部原文只进服务端日志、不进响应体**（A155①） |

**三扇门口**（逐处处置后的现状）：分档门（`to_http_error`，35 处）把 `FileNotFoundError` → 404、`JSONDecodeError` → 400、具名域判决 → 400 + 原文、其余 → 500 + 固定文案；边界门（`raise_boundary_error`，28 处）把域判决 → 400 + 原判决、具名的「不存在」类异常 → 404、其余 → 500 + 固定文案；一刀切那一族（`raise_internal_error`，10 处）因实测下游抛不出域判决而保持 500 + 固定文案。

> **已收口的一格（A386 / L316）**：分档门原先把 `ValueError` **泛档**放行成 400 并把**原文**照回 ⇒ 内部异常也会被回成 400 判决、且内部原文会发出去 ⇒ **L316 起那扇门只放行具名域判决**，其余 `ValueError` 一律 500 + 固定文案。

## 认证与错误口径

- 401：写操作缺 `verify_api_key`；403：路径越界；422：请求体字段不合法；503：`GET /api/status` 在管道不可用时降级；读数据接口在并发写替换窗口内有限重试耗尽时也回 503（`{"detail": "数据集正被写入，请稍后重试"}`，只重试 `PermissionError`，`FileNotFoundError` 仍是 404；A356 / L337）。

**只读节看得见、但改不了（L327 / A272）**：`GET /api/config` 回显的各节里，`versioning` / `visualization` / **`multilingual`** 三节**不在** `POST /api/config` 的可写清单里（可写的是**七节**：`augmentation` / `quality` / `dedup` / `export` / `vector` / `rag` / `multimodal`）⇒ 送这三节回来会落进响应的 `ignored_keys`（**出声、不静默、也不写入**），要改它们只能改 `config.yaml` 并重启。`multilingual` 自 L327 起进回显面：它四只键（`enabled` / `default_target_lang` / `supported_langs` / `translate_batch_size`）从 L217 起就有正牌读者（语言画像与翻译两条端点在**运行时**消费它们）⇒ 按「**有读者 ⇒ 必须可见**」整节可见；**可见 ≠ 可改** —— 它**仍不在**可写清单里。
- 所有时间数值单位为秒，内存数值单位为 MB；报告对象字段以 `augmentor/augmentor/__init__.py:6-22` 导出的 3.0 类名为准（旧名 `QualityReport` / `ValidationResult` 已移除）。

**`charts` 里那一格是「拼接」而不是「解析后的绝对落点」**（A342 / L312 写实）：这一面**只借** `require_within_dir` 那句判决（坏名字不许落到 `output_dir` 之外），交回的仍是 `output_dir / 名字` 的原形状；而同族的另两面（`pipeline.export_dataset` 与 `version_control`）交回的是**解析之后**的落点 ⇒ **两个形状并存**。这是**有意保留**的：上面那句文案（`visualizations/xxx.png`）是既成契约，而**改形状要连页面一起改**。

## 相关文档

[使用指南](README.md) · [SDK 速查](04-SDK速查.md) · [架构](02-架构.md) · [部署与变量权威](10-部署指南.md) · [FAQ](12-常见问题.md) · [示例](09-使用示例.md) · [平台概览](01-概览.md) · [服务端](05-服务端.md) · [Web 客户端](06-Web客户端.md) · [CLI](07-CLI.md) · [数据流](08-数据流与交互.md) · [运维](11-部署运维观察.md)
