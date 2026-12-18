# augmentor 线上对标：LLM 数据增强 / 合成数据 / 评测平台公开资料 → 进化候选

- 日期：2026-12-18
- 方法：中英文 web 搜索（多组查询，见文末查询清单），对照仓库文档与源码。
- **取证限制（如实写）**：本环境的 `web_fetch` 对全部外部域名被 SSRF 拦（DNS 解析到私网地址），
  所以**本轮没有逐页打开任何链接**，只有搜索摘要与页面标题。每条来源都标了档位；
  标「摘要」的只能当线索，不能当事实。**页面无可见日期的一律写「未知」，不编日期。**
- 对照的仓库现状：`docs/projects/augmentor/`、`docs/work/augmentor/audits/`
  （2026-12-16 剩余清单 / 缓存数据 / Web 可用性，2026-12-17 版本聚合 / 质量闸降级）、
  `augmentor/api/`、`augmentor/web/src/` 与 `augmentor/OPTIMIZATION_LOOP_2.md` 的现量。

## 1. 公开信息能证明什么 / 不能证明什么

**能证明（多源一致、可复核）**
- **合成数据已是常规工序，不是研究玩具**：主流开源/官方工具都把「生成 → 过滤/打分 → 去重/评测」
  做成可组合流水线（distilabel、DataDreamer、Data-Juicer、NeMo Curator 的合成数据指南；
  另有 ACL 2025 的合成数据教程）。它们解决的是同一种工程形状：**生成器只是第一段，
  后面必须有筛选与评测**。
- **LLM-as-judge 已被系统化，且公开研究强调偏差与使用条件**：arXiv 上有专门的综述
  （2411.15594），ACM 2025 的指南性论文明确说「可以用，但必须在保证评测有效性的条件下」，
  另有一篇 2025 的实证研究质疑 LLM judge 能否替代人类评测者。结论不是「judge 不可用」，
  而是「judge 要有 rubric、要有校准/一致性证据」。
- **数据集版本管理的主流是「快照/内容寻址 + 分支」，不是往目录里复制文件**：
  lakeFS 提供 Hugging Face Datasets 的版本化集成，Oxen.ai 的 2024 工具综述也在比较
  Git-LFS / Hub / 专用数据版本工具。这一条只证明「有这类工具」，不证明哪种最适合本仓。
- **可观测性侧，基数纪律是被明确写进官方实践的**：Prometheus 的 naming / instrumentation
  文档把 label 当作「区分同一指标的维度」，OpenTelemetry 的 GenAI 语义约定给出标准的
  metric 名。两边都没有「随便加 label」的空间。
- **中文资料同样在讲合成任务与领域训练**：华为云盘古的「创建合成任务」帮助页（2025-06-30），
  InfoQ 中文关于用 DeepSeek R1 做领域特定语言训练的文章（2025-03-20）。

**不能证明**
- 不能证明这些工具的默认参数、效果或成本在 augmentor 的语料上成立：公开资料没有针对
  本仓数据的统一基准，任何「用了就能提升」都是推断。
- 不能证明某个具体版本的 API 形状或行为细节：本轮只能看到摘要，页面也会更新。
- 不能证明商业平台（各云厂商的合成数据/评测服务）的内部实现；只能证明它们的产品面存在。
- 不能证明 LLM judge 的分数与人工判断在**我们的**任务上一致；那必须自己测。

## 2. 可引用来源（16 条，逐条给链接、日期与档位）

| # | 来源 | 链接 | 日期 | 档位 / 能支撑什么 |
|---|---|---|---|---|
| 1 | A Survey on LLM-as-a-Judge（arXiv 2411.15594v6） | https://arxiv.org/abs/2411.15594 | 2024-11-23（v6 更新） | 论文索引元数据；judge 的问题面综述 |
| 2 | Can LLMs Replace Human Evaluators?（arXiv 2502.06193v3） | https://arxiv.org/abs/2502.06193 | 2025-02-10 | 论文索引元数据；judge 与人类的一致性研究 |
| 3 | Principles and Guidelines for the Use of LLM Judges（ACM） | https://dl.acm.org/doi/10.1145/3731120.3744588 | 2025-07-18 | 搜索摘要；judge 使用条件与有效性 |
| 4 | NeMo Framework User Guide 25.07：Synthetic Data Generation | https://docs.nvidia.com/nemo-framework/user-guide/25.07/datacuration/syntheticdata.html | 版本 25.07（2025），页面日期未知 | 搜索摘要；官方文档的合成数据工序 |
| 5 | distilabel（argilla-io） | https://github.com/argilla-io/distilabel/tree/main | 未知 | 搜索摘要；合成数据 + AI feedback 流水线框架 |
| 6 | DataDreamer | https://github.com/datadreamer-dev/DataDreamer | 未知 | 搜索摘要；提示→生成→训练的合成数据框架 |
| 7 | Data-Juicer 文档 | https://datajuicer.github.io/data-juicer/en/main/index | 未知 | 搜索摘要；数据清洗/合成/分析的可组合算子 |
| 8 | Inspect（UK AI Security Institute） | https://inspect.aisi.org.uk | 未知（gov.uk 发布稿 2024-05-10） | 搜索摘要；评测框架的产品面 |
| 9 | Cleanlab：detect bad data in instruction tuning dataset | https://cleanlab.ai/blog/filter-llm-tuning-data | 2026-11-14 | 搜索摘要；指令微调数据的质量筛选 |
| 10 | Cleanlab：systematically improving OpenAI model data | https://cleanlab.ai/blog/learn/fine-tune-LLM | 2026-11-20 | 搜索摘要；以数据为中心的质量工具 |
| 11 | Oxen.ai：Best AI Data Version Control Tools | https://www.oxen.ai/blog/the-best-ai-data-version-control-tools | 2024-12-27（窗口外，仅背景） | 搜索摘要；数据版本工具横评 |
| 12 | lakeFS：HuggingFace Datasets integration | https://docs.lakefs.io/integrations/huggingface_datasets/ | 未知 | 搜索摘要；数据集版本化的集成面 |
| 13 | Prometheus：Metric and label naming | https://prometheus.io/docs/practices/naming/ | 未知（活文档） | 搜索摘要；label 是维度、要低基数 |
| 14 | Prometheus：Instrumentation | https://prometheus.io/docs/practices/instrumentation/ | 未知（活文档） | 搜索摘要；同一指标用 label 而不是多指标 |
| 15 | OpenTelemetry GenAI semantic conventions：metrics.yaml | https://github.com/open-telemetry/semantic-conventions-genai/blob/main/model/gen-ai/metrics.yaml | 未知 | 搜索摘要；GenAI 标准 metric 名 |
| 16 | 华为云盘古：创建合成任务 | https://support.huaweicloud.com/intl/zh-cn/helppanel-pangulm/pangulm_01_0005.html | 2025-06-30（页面写明更新时间） | 搜索摘要；中文云产品的合成任务面 |
| 17 | Langfuse：Doubling Down on Open Source | https://langfuse.com/blog/2025-06-04-open-sourcing-langfuse-product | 2025-06-04 | 搜索摘要；LLM 可观测性产品的开放面 |
| 18 | ACL 2025 Tutorial：Synthetic Data in the Era of LLMs | https://aclanthology.cn/2025.acl-tutorials.7/ | 2025 | 搜索摘要；学术教程 |

> 条目 11 超出 2025–2026 窗口，只作为「版本管理工具谱系」的背景；其余条目均落在窗口内或为活文档。

**查询清单**（本轮实际发出的查询组）：英文 `synthetic data generation LLM open source framework 2025`、
`LLM-as-a-judge evaluation framework 2025 best practices`、`dataset versioning tools 2025`、
`LLM training data quality curation pipeline 2025`、`Prometheus label cardinality best practices`、
`NeMo Curator synthetic data 2025`、`Data-Juicer LLM data processing 2025`、
`Inspect AI evaluation framework 2025`、`OpenTelemetry GenAI semantic conventions`、
`OpenAI fine-tuning dataset JSONL format 2025`、`Hugging Face datasets 3.0 release 2025`、
`MLflow 3.0 LLM evaluation 2025`、`Langfuse LLM observability open source 2025`；
中文 `大模型 合成数据 数据增强 2025 工具`、`合成数据 大模型 2025 中文 技术文章`。

## 3. 仓库现状对照（能力面 / 现状 / 证据）

| 能力面 | 现状 | 证据（现量） |
|---|---|---|
| 数据增强流水线 | 有：提示变体、质量过滤、去重、断点续传、并行/异步引擎 | `augmentor/augmentor/pipeline.py:185`（`_variants_prompt`）、`:275`（`_filter_by_score`） |
| 质量评分 | 有：语义相似度 + 相关性（CrossEncoder 可选）+ 多样性，n-gram 降级且可观测 | `augmentor/augmentor/quality.py:279`（`score`）、`:548`（`degradation`） |
| 去重 / 泄漏 / 隐私 / 校验 | 有：训练-测试集泄漏检测、PII 脱敏、数据集形状校验 | `augmentor/augmentor/leakage.py:315`（`LeakageDetector`）、`:467`（`detect_leakage`） |
| 版本 / 备份 / 依赖登记 | 有：两套版本管理、备份索引、依赖血缘 | `augmentor/augmentor/versioning.py:212`、`version_control.py:232` |
| 导出 / 转换 | 有：多格式导出与互转 | `augmentor/augmentor/export_enhanced.py:29`（`ExportFormat`） |
| API 面 | FastAPI 16 个路由模块；`/api/status` 已含响应缓存读数 | `augmentor/api/routes/status.py:56`、`:136` |
| Web 面 | React + antd 多页（增强 / 分析 / 数据 / 导出 / 多模态 / 质量 / 安全 / 系统 / 版本…） | `augmentor/web/src/pages/` |
| 指标出口 | **只有 `/api/status` 的 JSON**；augmentor 侧没有 `/metrics`（laiyipao 有） | `augmentor/api/routes/status.py`；跨项目对照 |
| 评测 | **数据质量基准**（pass_rate / 平均分 / 多样性 / 重复率），不是模型输出评测 | `augmentor/augmentor/benchmark.py:30`（`QualityBenchmark`） |
| 合成数据 | 单轮变体生成 + 质量闸；**没有验证器回路、没有对 held-out 评测集的去污染、没有 provenance 清单** | 上两行 + `leakage.py` 只做两集之间比对 |

## 4. 五条候选进化建议

### 候选 1：合成数据「生成 → 验证 → 去污染」闭环（含 provenance）
- **用户价值**：增强产物从「prompt 变体 + 相似度闸」升级为「带验证器与评测集去污染的合成数据」；直接降低把评测题或低质样本混进训练集的概率。
- **差距证据**：`augmentor/augmentor/pipeline.py:185`（单轮变体提示）、`:275`（只按质量分过滤）；`augmentor/augmentor/leakage.py:315` 的泄漏检测是「两份本地数据集之间」的比对，没有对公开评测集的登记与去污染；版本元数据里也没有「这条数据由哪个 prompt/模型/父版本生成」的字段。
- **工作量**：M。
- **风险**：验证器本身带偏（judge 误差会被当成真值）；模型成本与延迟；去污染需要维护评测集清单。
- **可验证验收口径**：给一份种子，其中 3 条与 held-out 集逐字/近似重复 ⇒ 运行后产物里零重复，报告列出 `dropped_by_decontamination` 条数与来源集名；去掉验证器（注入）⇒ 那 3 条当场出现（反证）；无模型时报告显式降级而不是静默 0。

### 候选 2：LLM-as-judge 作为质量闸的新维度（rubric + 理由 + 一致性校准）
- **用户价值**：现有质量分衡量「像不像原问题」，衡量不了「答得对不对、有没有幻觉、是否符合格式」；judge 能把这三类变成可筛选的分数与理由，供人审。
- **差距证据**：`augmentor/augmentor/quality.py:279` 的维度只有语义相似度/相关性/多样性；`:548` 只报后端降级；没有 rubric、没有理由文本、没有成对比较或位置交换。
- **工作量**：M。
- **风险**：judge 偏差（位置/长度/自我偏好）、成本、可重复性；必须把「judge 不可用」当降级而不是失败。
- **可验证验收口径**：固定 rubric 下，同一对样本交换 A/B 位置两次 ⇒ 判决一致（位置偏置用例）；同一输入重复评分方差低于阈值；judge 后端不可用时 `degradation()` 多一维且报告可见；注入「恒返回 1.0」的假 judge ⇒ 一致性用例红。

### 候选 3：augmentor 侧的 `/metrics` 可观测出口（Prometheus 文本 + 基数守卫）
- **用户价值**：现在只有 `/api/status` 这一份 JSON，运维无法做时间序列、告警或跨实例汇总；laiyipao 已有 `/metrics`，两个子项目口径不一致。
- **差距证据**：`augmentor/api/routes/status.py:56`（响应缓存读数）是唯一的指标出口；全仓没有 `/metrics` 路由；`quality_trend`、`checkpoint`、`dedup` 的计数只能靠 JSON 快照。
- **工作量**：S。
- **风险**：label 基数失控（必须带基数守卫）；多 worker 下是进程内口径，需要写清。
- **可验证验收口径**：`GET /metrics` 返回 Prometheus 文本，含固定指标名与 HELP/TYPE；`METRICS_ENABLED=false` 时 404/关闭；静态 AST 守卫禁高基数 label 来源（`user_id`/原始路径/Host…），注入一个 `user_id` label ⇒ 守卫红；序列数上限用例（对齐 OTel 每 stream 2000）。

### 候选 4：版本内容寻址 + 血缘清单（manifest）
- **用户价值**：同一内容的多次快照共享存储，版本可追溯到父版本、生成 prompt/模型与数据哈希，回滚与审计才可信。
- **差距证据**：`augmentor/augmentor/versioning.py:212` 每版写一份全量 `data.json`；`OPTIMIZATION_LOOP_2.md` 的 A409 明说「N 次增强 = N 份全量副本」，只靠 `max_versions` 封顶；`VersionInfo` 只有 label/description/created_at/item_count/metadata，没有 sha256/parent/prompt 字段。
- **工作量**：M。
- **风险**：存量版本迁移；并发建版；Windows 文件锁。
- **可验证验收口径**：同内容建两版 ⇒ 磁盘只多一份数据文件（内容寻址去重），两版 manifest 的 sha256 相同、parent 指向正确；旧版本仍可 `load_version` 读回；并发建版 20 次 ⇒ 版本不丢（现量守已有）。

### 候选 5：导出产物带数据集卡（dataset card / datasheet）+ 训练清单
- **用户价值**：导出的不只是一堆数据文件，还有「这份数据从哪来、什么字段、多少条、怎么切分、有哪些已知缺陷」；接收方（训练方）能直接训练与复现。
- **差距证据**：`augmentor/augmentor/export_enhanced.py:29`（`ExportFormat`）与 `export.py` 只写数据格式；没有 README/dataset card、没有 `manifest.json`（split/字段/条数/hash）；也没有 Hub 推送面。
- **工作量**：S。
- **风险**：模板漂移；若加 Hub 推送会引入网络与凭据（可先只做本地卡）。
- **可验证验收口径**：导出目录含 `data.*` + `README.md`（含来源、字段、条数、许可占位）+ `manifest.json`（split、字段、逐文件 sha256）；离线导出零网络；不给模板时仍产出最小卡。

## 5. 最推荐的 2 条

- **候选 1（合成数据闭环）**：它是 augmentor 的核心价值面，且能把已有零件（变体生成、质量闸、泄漏检测、版本）串成一条可审计的链路；验收可以用「注入重复样本必被拦下」直接证伪。
- **候选 2（LLM-as-judge 质量维度）**：它是候选 1 的验证器的现成来源，也是当前质量分最大的缺口（只有相似度，没有正确性/格式/幻觉维）；公开资料给的是「必须校准」的方法，而不是「接个模型就行」的承诺，验收可以按位置交换与方差上限钉死。

> 候选 3 是最便宜的独立收益（S，且与 laiyipao 口径统一）；若只求一轮内可见的运维价值，可把它排在候选 1 之前做。
