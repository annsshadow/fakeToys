# 企业级 AI 训练数据平台 — 使用指南

> **现量复核**（2027-01-03）：依据 `augmentor/augmentor/__init__.py:24`（版本 3.0.0）、`augmentor/requirements-core.txt:16-17`（Python ≥ 3.12）、`augmentor/api/main.py`（83 操作 / 78 路径 / 13 tag）、`web/src/App.tsx:20-30`（11 个功能页；另有 NotFound 兜底页，`web/src/pages/*.tsx` 共 12 个页面组件）、`augmentor/pytest.ini:15`（覆盖率门槛 99%）。本册是使用指南；端点逐条契约见 [03-API文档.md](03-API文档.md)，部署细节见 [10-部署指南.md](10-部署指南.md)。

- [架构说明](02-架构.md)
- [API 文档](03-API文档.md)
- [SDK 速查](04-SDK速查.md)
- [部署指南](10-部署指南.md)
- [常见问题（FAQ）](12-常见问题.md)
- [使用示例](09-使用示例.md)
- [平台概览](01-概览.md)
- [服务端](05-服务端.md)
- [Web 客户端](06-Web客户端.md)
- [CLI](07-CLI.md)
- [数据流与交互](08-数据流与交互.md)
- [部署运维观察](11-部署运维观察.md)

---

## 1. 环境要求

| 项目 | 要求 |
|------|------|
| Python | **3.12+**（核心依赖下限由 `numpy>=2.5.5` 决定，见 `augmentor/requirements-core.txt:16-17`） |
| Node.js | **22.12+**（仅构建 Web UI 需要；Vite 8.4.6 要求 `^20.19.0 \|\| >=22.12.0`，Vitest 5.1.2 要求 `^22.12.0 \|\| ^24.0.0 \|\| >=26.0.0`，交集为 `^22.12.0 \|\| ^24.0.0 \|\| >=26.0.0`。前端栈锁定版本：React 19.3.1 / AntD 6.7.5 / ECharts 6.1.0 / React Router DOM 7.18.8 / Axios 1.23.0 / Zod 4.6.7 / Vite 8.4.6 / Vitest 5.1.2 / TypeScript 5.9.3） |
| 操作系统 | Windows / Linux / macOS |

### 依赖分层

`requirements.txt` 分组：核心依赖必需，可选依赖缺失时自动降级，不会导致进程崩溃。`requirements-core.txt` 当前下限：`requests>=2.34.2,<3.0.0`、`pyyaml>=6.0.5,<7.0.0`、`ruamel.yaml>=0.19.1,<1.0.0`、`numpy>=2.5.5,<3.0.0`、`pandas>=2.0.0`、`openpyxl>=3.1.0`、`psutil>=7.2.2`、`fastapi>=0.168.5,<1.0.0`、`uvicorn>=0.58.0,<1.0.0`、`pydantic>=2.14.4,<3.0.0`、`python-multipart>=0.0.37`、`httpx>=0.29.0,<1.0.0`。Python 侧核心包共 109 个 `.py` 文件（不含 tests）。

## 2. 快速开始

```bash
cd augmentor
pip install -r requirements.txt
cp config.yaml config.local.yaml       # config.yaml 是出厂默认；另存一份再改，用 --config 指向
python cli.py --help                   # 37 个子命令，分 9 组
python api/main.py                     # 启动 REST + Web UI（web.host / web.port 读配置）
```

打开 `http://<host>:<port>` 使用 Web UI；`http://<host>:<port>/docs` 是 Swagger 交互文档。登录凭据与 API key 由部署环境注入，详见 [10-部署指南.md](10-部署指南.md) 的「环境变量（唯一权威）」一节。

## 3. 三条驱动路径

同一套能力可通过三种方式调用，行为一致：

| 方式 | 入口 | 适用 |
|------|------|------|
| Python SDK | `augmentor.pipeline.AugmentorPipeline` | 脚本、二次开发，见 [04-SDK速查.md](04-SDK速查.md) |
| CLI | `cli.py`（37 子命令 / 9 组） | 批处理、运维，见 [07-CLI.md](07-CLI.md) |
| REST + Web UI | `augmentor/api/main.py`（83 操作 / 78 路径 / 13 tag） | 管理端与前端，见 [03-API文档.md](03-API文档.md) |

Web UI 共 11 个功能页：DataManagement、Analysis、Versions、Settings、Augmentation、Dashboard、Quality、Export、Multimodal、Security、System（依据 `web/src/App.tsx:20-30,34-90,147-159`）；另有不在菜单中的 `NotFound` 兜底页，`web/src/pages/` 下共 12 个页面组件（`tests/unit/test_doc_contract_numbers_l200.py` 的 `page_count()` 口径）。

## 4. 典型工作流

1. **导入**：CSV / Excel / JSON 落入数据白名单根目录（默认 `data/`）。
2. **准备**：`POST /api/dataset/validate` → `POST /api/dataset/stats` → `POST /api/dataset/auto-config`。
3. **增强**：`POST /api/augment/start` 起后台任务，`GET /api/augment/progress` 轮询，`GET /api/augment/report/{task_id}` 读报告。
4. **质控**：`POST /api/quality/evaluate`、`POST /api/quality/health-gate`、`POST /api/leakage/check`。
5. **版本与导出**：`POST /api/versions/create`，`POST /api/data/export`（13 种格式，见 `augmentor/augmentor/export_enhanced.py:29-60`）。

端到端代码片段见 [09-使用示例.md](09-使用示例.md)；操作语义见 [12-常见问题.md](12-常见问题.md)。

## 5. 配置要点

配置由 `augmentor/config.py` 定义。配置文件为 `config.yaml`，通过 `--config` 指定其他路径。
**全部**配置段与逐节键清单如下——这张表不是「挑重要的写」：它与 `AppConfig` 的 `fields()` 逐节逐键全等；出厂 `config.yaml` 同样由 `tests/unit/test_config_three_side_l222.py` 对账（节要么整节写全，要么整节注释列全：`logging` 在出厂文件里整节注释、默认不装配，但 `AppConfig` 与表仍含它）。新增键忘了同步文档会直接红。

| 配置段 | 键清单 | 说明 |
|--------|--------|------|
| `models` | `default` + 每个后端一条目 | 默认模型后端，可选 `ernie` / `openai` / `ollama` / `claude` / `gemini`；每条目内 `temperature` / `top_p` / `max_output_tokens` / `request_timeout` 的区间住在 `augmentor/config.py` 的常量里 |
| `app` | `name` `version` `debug` | **出厂文件里写了而产品侧零读者的节**：`AppConfig` 没有对应字段，而校验器按 `META_TOP_SECTIONS` 把它免检，所以它不在死键普查的覆盖面上（机器证据与处置见账本 A276） |
| `augmentation` | `variants_per_seed` `num_threads` `auto_save_interval` `max_retries` `retry_delay` `max_retry_wait` `retry_jitter` `request_timeout` | 变体数量、并发线程、增量保存间隔；后五只是模型请求的重试与超时档 |
| `quality` | `enabled` `threshold` `weights` | 质量闸与阈值；权重为 [`语义相似度`, `回答相关性`, `多样性`]，默认 [0.3, 0.4, 0.3] |
| `dedup` | `enabled` `threshold` | 相似度高于 `threshold`（默认 `0.9`）判定为重复 |
| `export` | `default_format` `formats` | 导出格式清单与默认档 |
| `context` | `enabled` `num_turns` | 增强时将本条种子的最近 N 轮 history 传给模型并保留在变体中；关闭后不传历史。无历史时仍为单轮。 |
| `versioning` | `enabled` `storage_dir` `auto_snapshot` `max_versions` `history_limit` | 版本存储目录、增强后自动快照、自动快照保留份数（超出删最旧）与版本操作历史保留条数（超出删最旧） |
| `sampler` | `enabled` `dimensions` | 覆盖度采样的开关与分布维度清单 |
| `expander` | `enabled` `strategies` | 领域扩展的开关与策略清单 |
| `tracker` | `enabled` `metrics` | 实验追踪的开关与指标名清单 |
| `visualization` | `enabled` `types` | 出图开关与图表类型清单 |
| `multilingual` | `enabled` `supported_langs` `default_target_lang` `translate_batch_size` | 翻译增强；四键自 L217 起由 `augmentor/language.py` 消费，经 `/api/dataset/language-profile` 与 `/api/dataset/translate` 生效（`enabled` 出厂 `false`） |
| `rag` | `enabled` `default_format` `chunk_size` `chunk_overlap` | 分块大小与重叠，要求 `chunk_overlap < chunk_size`；`default_format` 是切块导出格式 |
| `evaluation` | `enabled` `metrics` `generated_field` `reference_field` | BLEU / ROUGE-L / 相似度；三只非闸门键自 L219/L220 起接进 `/api/dataset/evaluate` 的省略支路（权威序 请求参数 > 配置键 > 内置默认，出厂值与被替换的硬编码默认同值 ⇒ 零漂移）。两侧字段名在接线前写死在请求模型上（`"output"`），所以配置那两只键当时**没有任何可达消费点**，L220 把请求默认改成 `None` 哨兵才接得动 |
| `vector` | `enabled` `backend` `dimension` `storage_dir` `collection` | `faiss` 或 `chromadb`；向量库维度、持久化目录与集合名 |
| `multimodal` | `enabled` `image_extensions` `audio_extensions` | 支持的文件扩展名 |
| `benchmark` | `enabled` `baseline_file` `metrics` | 基准文件与指标清单 |
| `active_learning` | `enabled` `strategy` `batch_size` `max_iterations` | `uncertainty` / `diversity` / `hybrid` / `random` |
| `frameworks` | `enabled` `frameworks` | `langchain` / `llamaindex` |
| `web` | `host` `port` `static_dir` `data_roots` `cors_origins` `cors_credentials` `max_upload_bytes` `rate_limit_max_requests` `rate_limit_window_seconds` `rate_limit_exempt_paths` | 监听地址与静态目录、可读数据根白名单、CORS 两键、上传体字节闸与限流三键 |
| `logging` | `level` `file` `format` | 日志级别、输出文件与格式串；这三键的读者在装配面（`augmentor/logging_setup.py`），不在产品树 |

> **本节不复制「哪只键有人读」的结论**：某只键当前是不是只写不读，权威在
> `tests/unit/test_config_reader_census_l217.py` 的档位名单（逐键带可证伪的证据）。这张表若也写一份，
> 就成了第二事实来源——这正是本仓一直在收的那族缺陷。

校验规则由 [02-架构.md](02-架构.md) 的配置节给出；**部署期变量表只在 [10-部署指南.md](10-部署指南.md) 保留一份**，本册不重复。

## 6. 命名变更（3.0）

`augmentor.QualityReport` 与 `augmentor.ValidationResult` 已移除，改为 `PipelineQualityReport` / `DatasetQualityReport` / `DataValidationResult` / `ConfigValidationResult`（`augmentor/augmentor/__init__.py:6-22`）。旧导入会 `ImportError`。

## 7. 开发校验

```bash
pytest --cov=augmentor --cov-report=term-missing     # 覆盖率门槛 99%
```

覆盖率门槛来自 `augmentor/pytest.ini:15` 的 `--cov-fail-under=99`。文档守卫会随文档重钉 census 常量，不要为了迁就旧守卫保留过时数字。
