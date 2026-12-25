# AI 训练数据增强工具

用于生成房产客服问答场景的 AI 模型训练数据，基于多种 LLM API 和 NLP 增强技术，将少量种子数据扩充为多轮问答对。

## 功能特性

- **多模型支持**: 百度 ERNIE、OpenAI、Ollama、Claude、Gemini
- **智能增强**: 自动将种子数据扩充为多种提问方式
- **质量控制**: 语义相似度、回答相关性、多样性多维评分
- **智能去重**: 基于向量相似度的智能去重
- **断点续传**: 支持中断后继续处理
- **多格式导出**: 13 种，清单以 `ExportFormat` 枚举为准（`GET /api/export/formats` 实时可查）
- **流式处理**: 支持大数据集的分块处理
- **数据集对比**: A/B测试对比功能
- **数据集验证**: 格式验证和数据清洗
- **格式转换**: 多种格式之间的转换
- **隐私脱敏**: 可配置 PII 模式（含增强模式），输出命中明细
- **泄漏检测**: 训练集/测试集之间的完全重复与模糊重复检测
- **就绪审计**: 把脱敏、重复、空字段、泄漏信号合成一个 go / no-go 判定
- **数据画像与离群点**: 字段完整度、长度分布、高频关键词；Z-Score / IQR 长度离群检测
- **HTTP API + Web 界面**: 83 个 REST 端点，全部声明响应契约；React 前端 12 个功能页

## 数据格式

训练数据为 JSON 数组，每条记录包含以下字段：

```json
{
  "input": "",
  "instruction": "用户提问内容",
  "output": "客服回答内容"
}
```

## Web 界面

前端在 `web/`（React 18 + Ant Design 5 + Vite）。

```bash
cd web
npm install
npm run dev      # http://localhost:3000，/api 自动代理到 :8000
```

```bash
npm run build    # tsc --noEmit && vite build → web/dist
npm run lint     # eslint --max-warnings 0
npm test         # vitest run
```

功能页：

| 路径 | 页面 | 覆盖能力 |
|------|------|----------|
| `/dashboard` | 仪表盘 | 健康状态、模型列表、版本快照、快速增强入口 |
| `/` | 数据管理 | 文件列表、分页与搜索、编辑/删除、上传、载入演示数据、按格式导出、格式转换（写边十二档，`xls` 只在读边认）、合并（去重只控开/关，阈值不可调）、分割（三段比例 + 分层/打乱/种子，卡上写明两条支路的判据不同）、采样（三种方法 + 条数/比例/种子/分层字段，卡上写明 `ratio` 越界只有 random 支会拦）、多源聚合（四策略 + 「来源名 → 文件」映射，冲突明细逐条渲出）、转成 RAG 检索格式（三档 + 「服务端默认」那一档）、批量翻译（逐条调模型、按 token 计费，要勾选确认才能点；落盘口 `output_file` 可选——留空整份译文只在本次响应里、刷新即失，给了就原子写进白名单数据根并回显已 resolve 的绝对路径，卡上写明越界落点回 403 且模型调用 0 次、`text_key` 那一格后端零判决、没翻成的条目回退原文所以「200 且 failed=0」不等于翻成了） |
| `/augment` | 数据增强 | 启动增强任务、进度、断点列表 |
| `/quality` | 质量中心 | 评估 / 去重 / 报告 / 清洗 / 标注 / 基准 / 离群点检测 / 数据画像 / 结构校验（basic·strict·chat 三档预设）/ 健康门禁（四个健康分权重 + pass_rate·duplicate_rate·completeness 三档阈值 + warning 是否阻断，评估的 `pass_rate` 可一键喂入） |
| `/security` | 数据安全 | 隐私脱敏 / 泄漏检测 / 就绪审计 |
| `/export` | 导出中心 | 格式清单、预览、批量导出 |
| `/analysis` | 数据分析 | 覆盖度分析、统计、可视化图表、语言画像、生成集对比评估、内容检索（exact·contains·ngram·fuzzy·regex 五档，带命中高亮）、语义相似检索（前 K 条与被编码字段可调，回显本次生效的后端/维度/集合）、增强前后影响（四项增益各标量纲，规模增益门槛可调，判为有/无增益）、逐字段统计（限定字段可选、质量三指标注明与所选字段无关、空数据集如实出声）、特征普查（覆盖率升序、稀疏字段与意图分布）、双集对比（质量面 A/B/差值、重叠九指标、字段对照逐条值差异、匹配键可选） |
| `/multimodal` | 多模态 | 单条处理、目录扫描 |
| `/versions` | 版本管理 | 版本列表、对比、回滚、历史 |
| `/settings` | 配置管理 | 读取 / 覆盖配置、模型列表、按数据集观测值推荐质量与去重阈值（只填进表单，不直接落盘）、配置文件校验（路径留空就是校验服务自己正在用的那份 `AUGMENTOR_CONFIG_PATH`；卡上写明这一支**校验不通过也回 HTTP 200**、红绿只看 body 里的 `is_valid`，而「合法」不等于没有问题清单——出厂那份实测 `is_valid` 为 true 却带着 5 条「环境变量未设置: …_API_KEY」的警告，行号那一格恒为空所以不提供跳到出错行），以及写操作鉴权（把服务端 `AUGMENTOR_API_KEY` 那一份保存在**当前标签页内存**，请求拦截器随每个请求送出 `X-API-Key`；不写 localStorage/sessionStorage，刷新页面即需重新输入；卡上写明这不是登录、也不替代 HTTPS） |
| `/system` | 系统状态 | 服务综合状态、依赖明细、降级功能（这一面自 L236 起单独取数、卡上单独一只刷新按钮，走的是不碰管道的 `/api/system/dependencies`；综合状态要真构造管道所以更容易拉不动，拉不动时这份依赖诊断照旧渲染，页面写明它的来源）、向量库状态、数据备份（列出 / 创建 / 恢复 / 删除四只；源文件从 `/api/data/list` 取候选也允许手填，卡上写明该候选只列 `train_data*.json`、窄于白名单，以及同名覆盖会在索引里留两行、校验和不拦恢复、落点键叫 `output_path`、设了 `AUGMENTOR_API_KEY` 时这三只写操作要 key，key 在「配置管理 → 写操作鉴权」那张卡上存），以及数据集血缘（已登记数据集列表 / 登记 / 依赖图与校验问题三只；卡上写明 `edges` 在产品面上恒为空、登记过的数据集删不掉、`issues` 不查环、两支只读端点会把注册表目录建出来、CLI 与端点的默认注册表目录不是同一个地方），质量监控与自测（`monitor` 快照的三指标与告警逐条渲出，`auto-test` 五条判定按服务端顺序渲出；卡上写明回执里的 `processed` 各档都等于读入条数所以不是取舍读数、空数据集那一档 `metrics` 是**空对象**而不是三个 0、告警为 0 不等于「质量合格」、`suite` 这一格页面不送——服务端只认 default 而空串是 400），以及迁移与流式（`migrate` 走二次确认，规则一条不选等于三条全用而不是「不迁移」；`stream` 给 quality / dedup / clean / none 四档与 json / jsonl 两档格式；卡上写明 clean 那档一条不丢、改写落在内容里，「被丢掉」是本页算的读入 − 写出，产物已存在时整份覆盖且没有 409，这两支都写盘、都挂写操作门禁） |

> 服务层（`web/src/services/api.ts`）有一道**接线守门**测试：`api.ts` 导出的
> 每个函数都必须在页面源码里被真正引用（`import` 语句与注释都不算）。
> 「加了封装却忘了接页面」这类漏法类型检查、lint、覆盖率都发现不了。

## HTTP API

FastAPI 提供 **83 个端点**，全部声明 `response_model` —— `/openapi.json` 里
不存在「无 schema 的 200 响应」。契约由
`tests/integration/test_api_openapi_contract.py` 双向守门：既要每个端点都声明
契约，也要每个已声明契约的端点都真实存在。消费面同样对账到底：83 条操作**全部**有入口（`tests/unit/test_api_endpoint_consumption_l224.py`；L236 收掉最后两员——`POST /api/dataset/translate` 与 `GET /api/system/dependencies`——之后 `UNCONSUMED`、`CLI_ENTRY`、`NO_ENTRY` 三个名单都是空集，L322 又把两只 augment 端点接进页面；那把尺子带两支「空集也会响」的牙齿）。

```bash
uvicorn api.main:app --host 127.0.0.1 --port 8000
```

交互式文档见 `/docs`，端点总览与字段说明见 [API 文档](../docs/projects/augmentor/03-API文档.md)。

> **3.0 破坏性变更（API 面）**
>
> 1. **所有端点现在都声明 `response_model`。** 响应会按 schema 过滤：模型里
>    未声明的键会被**静默裁掉**。绝大多数端点的字段集与改动前一致（模型是按
>    真实响应逐个探测建的，不是读代码猜的），但从此「响应里有什么」由契约
>    决定，不再由 handler 的 `return` 决定。
> 2. `GET /api/augment/progress` 启用 `response_model_exclude_none=True`：
>    某个任务字段恰为 `null` 时，**该键会被整个省略**。这是为了让「无任务」
>    与「有任务」两种形态共用同一份 OpenAPI 契约而做的取舍。
> 3. `GET /api/demo/data` 不再返回 `JSONResponse`（那会绕过 `response_model`，
>    让契约退化成装饰）。响应形态不变，仍是**裸数组**。
> 4. **配置文件写入闭环修好了，写法有变**：`save_config` 现在把默认模型写进
>    `models.default`（`load_config` 唯一认的键），不再写顶层 `default_model`；
>    旧文件里的顶层 `default_model` 会被归一化进 `models.default`。
> 5. **密钥不再明文落盘**：写配置时，模型密钥只在原文件里是 `${ENV_VAR}`
>    占位符时才保留，否则从输出里移除。
> 6. `ConfigValidator` 里 `app` / `app.name` / `app.version` 由**必填降为可选**。
>    以前 `save_config` 写出的配置**必然校验失败**（`AppConfig` 不建模 `app` 段、
>    `load_config` 也从不读它），所以这是修 bug，不是放松校验。`models` /
>    `models.default` 仍为必填。
> 7. 新增两个路由分组：`dataset`（14 个端点，CLI 数据集工具的 API 化）与
>    `system`（13 个端点，依赖诊断 / 备份 / 监控 / 迁移等运维能力）。
>    写操作走 `verify_api_key` 鉴权。（14 / 13 为 3.0 发布时口径；现量 dataset 18 / system 18，以 [03-API文档.md](../docs/projects/augmentor/03-API文档.md) 为准。）

## 项目结构

```
augmentor/
├── augmentor/          # 核心增强包
│   ├── models/         # 模型后端
│   ├── data/           # 数据处理
│   ├── vector/         # 向量数据库
│   ├── frameworks/     # 框架集成
│   ├── config.py       # 配置管理
│   ├── pipeline.py     # 增强管道
│   ├── quality.py      # 质量评分
│   ├── dedup.py        # 智能去重
│   ├── export.py       # 多格式导出
│   ├── export_enhanced.py  # 增强导出
│   ├── streaming.py    # 流式处理
│   ├── comparison.py   # 数据集对比
│   ├── compare_enhanced.py  # 增强比较
│   ├── dataset_ops.py  # 数据集操作
│   ├── validation.py   # 数据验证
│   ├── converter.py    # 格式转换
│   ├── indexer.py      # 数据索引
│   ├── cache.py        # 缓存管理
│   ├── config_validator.py  # 配置验证
│   ├── analytics.py    # 数据分析
│   ├── cleaner.py      # 数据清洗
│   ├── quality_report.py  # 质量报告
│   ├── visualize_enhanced.py  # 增强可视化
│   ├── backup.py       # 数据备份
│   ├── search_enhanced.py  # 增强搜索
│   ├── statistics.py   # 数据统计
│   ├── version_control.py  # 版本控制
│   └── exceptions.py   # 自定义异常
├── web/                # Web前端 (React + Ant Design)
├── tests/              # 测试套件
├── docs/               # 文档
├── docker/             # Docker配置
├── archive/            # 归档文件
├── cli.py              # CLI入口
└── config.yaml         # 配置文件
```

## 环境要求

- **Python 3.10+**（实测结论：产品码语法下限 3.8，但测试套件与 `requirements-core.txt`
  里 `fastapi` / `uvicorn` / `requests` / `pytest` 的已装版本都要求 ≥3.10；
  Docker 镜像钉 `python:3.12-slim`，开发验证在 3.13.14 与 3.14.4 两套解释器上跑。
  核心依赖（numpy 2.5.5）与**全套可选依赖**（numpy 2.x / pandas 3.0 / chromadb 1.5）均需 3.12+）
- 依赖包见 `requirements.txt`

## 环境变量

运行前需设置模型 API 密钥（根据使用的模型）：

```bash
# 百度 ERNIE
export BAIDU_API_KEY=<your_api_key>
export BAIDU_SECRET_KEY=<your_secret_key>

# OpenAI
export OPENAI_API_KEY=<your_api_key>

# Anthropic Claude
export ANTHROPIC_API_KEY=<your_api_key>

# Google Gemini
export GOOGLE_API_KEY=<your_api_key>
```

## CLI 使用方法

全部 **37 个**子命令一览。help 文案由 `augmentor/cli/parser.py` 现提，
**权威出处是 `python cli.py --help`**；下方各小节的详细示例只覆盖其中一部分
（下表「下方有详细示例」一列标了 ✅ 的才有），漏看的命令先查这张表。

| 子命令 | 作用 | 下方有详细示例 |
| --- | --- | --- |
| `aggregate` | 聚合多个数据集 |  |
| `analyze` | 分析数据集 | ✅ |
| `annotate` | 自动标注 |  |
| `audit` | 数据集就绪审计（带 --gate 且未就绪时退出码为 1） |  |
| `augment` | 增强数据集 | ✅ |
| `auto-config` | 推荐数据管线参数 |  |
| `auto-test` | 自动化测试（带 --gate 且有失败用例时退出码为 1） |  |
| `backup` | 数据备份（verify 查到损坏时退出码 1） | ✅ |
| `benchmark` | 数据质量基准 | ✅ |
| `check-leakage` | 训练/测试集泄漏检测（带 --gate 且检出泄漏时退出码为 1） |  |
| `clean` | 数据清洗 | ✅ |
| `compare` | 对比两个数据集 | ✅ |
| `convert` | 转换数据集格式 | ✅ |
| `dependency` | 依赖管理（--action validate 发现问题时退出码为 1） |  |
| `doctor` | 运行时依赖诊断（带 --gate 且必需依赖缺失时退出码为 1） |  |
| `export` | 导出数据集 | ✅ |
| `features` | 检测数据集特征维度 |  |
| `health-gate` | 数据集健康度评分 + 质量门禁（门禁不通过时退出码为 1） |  |
| `merge` | 合并多个数据集 | ✅ |
| `migrate` | 数据迁移（带 --gate 且有失败条目时退出码为 1） |  |
| `monitor` | 质量监控 |  |
| `outliers` | 检测长度异常样本 |  |
| `preview` | 预览导出格式转换结果 |  |
| `profile` | 生成数据集画像 |  |
| `quality` | 质量评估、去重与报告 | ✅ |
| `quality-report` | 生成质量报告（带 --gate 且不通过时退出码为 1） | ✅ |
| `rag` | 转换为 RAG 训练数据格式 | ✅ |
| `sample` | 采样数据集 | ✅ |
| `sanitize` | PII 脱敏 |  |
| `search` | 搜索数据集 | ✅ |
| `split` | 分割数据集 | ✅ |
| `stats` | 数据集统计信息 | ✅ |
| `stream` | 流式处理大数据集 | ✅ |
| `validate` | 验证数据集格式（判负时退出码为 1） | ✅ |
| `validate-config` | 验证配置文件（报 ERROR 时退出码为 1） | ✅ |
| `version` | 版本管理 | ✅ |
| `visualize` | 可视化数据集 | ✅ |

> **退出码只有三种形状**：校验形命令（`validate` / `validate-config` /
> `dependency --action validate`）判负即 `1`；报告形命令（`quality-report` /
> `audit` / `check-leakage` / `doctor` / `auto-test` / `migrate`）**默认恒 0**，
> 加 `--gate` 才把各自的判决位翻译成退出码；`2` 恒为 argparse 用法错误。
> 哪些命令接了这套口径由 `tests/integration/test_cli_verdict_wiring.py` 从
> parser 声明与 handler 源码**双向推导**对账，不抄清单。
>
> **本表与「全部子命令」的相等关系由 `tests/unit/test_readme_cli_index_l204.py`
> 机器守门** —— 新增子命令而忘了更新 README，那条用例当场红。

### 数据安全：三个承诺功能的 CLI 入口

`sanitize` / `check-leakage` / `audit` 对应上面「功能特性」里承诺的隐私脱敏、
泄漏检测与就绪审计。三者此前的文档缺口是：功能列表承诺了、CLI 一节却一个示例都没有。

```bash
# PII 脱敏（--fields 指定要处理的字段；--extra 启用信用卡/URL 等误伤面较大的模式）
python cli.py sanitize --input raw.json --output masked.json --fields instruction output

# 训练/测试集泄漏检测（--gate 时检出泄漏即退出码 1，可直接当 CI 门禁）
python cli.py check-leakage --train train.json --test test.json --gate

# 就绪审计：把脱敏、重复、空字段、泄漏信号合成一个 go / no-go 判定
python cli.py audit --input data.json --gate
```

### 基本命令

```bash
# 增强数据集
python cli.py augment --input train_data.json --output augmented_data.json

# 导出数据集
python cli.py export --input data.json --output-dir exports/

# 质量评估
python cli.py quality --input data.json --report quality_2026-11-08-012-report.md

# 数据清洗
python cli.py clean --input raw_data.json --output clean_data.json

# 数据集对比
python cli.py compare --dataset-a data_v1.json --dataset-b data_v2.json

# 流式处理
python cli.py stream --input large_data.json --output processed.json --operation quality
```

### 数据集操作

```bash
# 合并数据集
python cli.py merge --inputs data1.json data2.json --output merged.json

# 采样数据集
python cli.py sample --input data.json --output sampled.json --size 1000

# 分层采样（按指定字段分组配额，字段留空会报错而不是退化成随机挑条）
python cli.py sample --input data.json --output sampled.json --method stratified \
    --size 1000 --stratify-key instruction

# 分割数据集
python cli.py split --input data.json --output-dir splits/

# 分层分割（--stratify 委托 DataSplitter；--no-shuffle 只回排段内顺序）
python cli.py split --input data.json --output-dir splits/ --stratify \
    --stratify-key instruction --seed 7

# 数据集统计
python cli.py stats --input data.json
```

### 验证和转换

```bash
# 验证数据集格式（判负 ⇒ 退出码 1；只有 warning 时不判负）
python cli.py validate --input data.json --preset basic

# 转换数据格式
python cli.py convert --input data.json --output data.jsonl --format jsonl

# 写成真正的 Excel 工作簿（可选依赖 pandas + openpyxl；输出名必须是 .xlsx）
python cli.py convert --input data.json --output data.xlsx --format excel

# 读回 Excel：读边认 .xlsx 与 .xls，全部列原样成行记录
python cli.py convert --input data.xlsx --output back.json --format json
# 老 .xls 只读不写：`--format xls` 由 argparse 直接拒，输出名写成 .xls 也在落盘前拒收
# （写老格式要 xlwt，不在依赖表里；名字下装 JSON 文本比拒绝更坏）

# 搜索数据集
python cli.py search --input data.json --query "租房" --method contains

# 验证配置文件（报 ERROR ⇒ 退出码 1；「写了没人读」的键只出声、不判负）
python cli.py validate-config --config config.yaml
# 同一批「没人读」不必先跑本命令：任何命令加载配置时就会打到 stderr（WARNING，不碰 stdout 也不改退出码）

# 数据分析（JSON：洞察 + 质量/多样性/完整性分数 + 覆盖分析 + 去重报告）
python cli.py analyze --input data.json
python cli.py analyze --input data.json --output analysis_report.json

# 数据清洗（规则式：--rules 可多选）
# 默认规则：去空 / 去重 / 去URL / 去HTML标签 / 去控制字符 / 空白归一化 / 标点归一化 / 去首尾空白
python cli.py clean --input data.json --output cleaned.json
python cli.py clean --input data.json --output cleaned.json --rules remove_empty remove_duplicates
# 保留 URL：把 remove_urls 从 --rules 里去掉（等价于旧的 --no-url-removal）
python cli.py clean --input data.json --output cleaned.json --rules remove_empty trim_whitespace

# 数据导出（单文件用 --output + --format；批量用 --output-dir + --formats）
python cli.py export --input data.json --output exported.json --format alpaca
python cli.py export --input data.json --output-dir out/ --formats jsonl csv
python cli.py export --input data.json --output sample.json --max-items 100 --shuffle --seed 42

# 质量报告
python cli.py quality-report --input data.json --output quality_report.json
# 想让它当 CI 门禁：加 --gate，「总体状态: 未通过」时退出码才变 1（不加则恒 0，报告照出）
python cli.py quality-report --input data.json --threshold 0.8 --gate

# 数据可视化（不传 --output 时生成图表；传 --output 时输出文本/JSON 报告）
python cli.py visualize --input data.json --output-dir visualizations/
python cli.py visualize --input data.json --output report.json --format json

# 数据备份
python cli.py backup --action create --input data.json --name my_backup
python cli.py backup --action list
python cli.py backup --action restore --name my_backup --output restored.json
python cli.py backup --action delete --name my_backup
python cli.py backup --action verify
python cli.py backup --action cleanup --max-backups 10

# 搜索（exact / contains / ngram / fuzzy / regex，支持 --offset 分页）
python cli.py search --input data.json --query "租房" --method contains
python cli.py search --input data.json --query "租房" --method fuzzy
python cli.py search --input data.json --query "租房" --method ngram --limit 20 --offset 10

# 统计（逐字段填充率 / 平均长度 / 唯一值 + 整体质量指标）
python cli.py stats --input data.json
python cli.py stats --input data.json --output stats.json

# 比较（质量向 A/B 结论 + 重叠度对比 + 建议；名称缺省取文件名 stem）
python cli.py compare --dataset-a data1.json --dataset-b data2.json
python cli.py compare --dataset-a data1.json --dataset-b data2.json --output comparison.json
python cli.py compare --dataset-a data1.json --dataset-b data2.json --name-a 线上集 --name-b 候选集

# 版本管理（单一后端 DatasetVersionManager，独立 --versions-dir）
python cli.py version --action create --input data.json --description "初始版本"
python cli.py version --action list
python cli.py version --action history          # 操作日志（JSON，按时间倒序）
python cli.py version --action compare --version v1.0.0 --version-b v1.0.1
python cli.py version --action compare --version v1.0.0   # 缺省与当前版本比较
python cli.py version --action load --version v1.0.0 --output loaded.json
python cli.py version --action rollback --version v1.0.0
```

> **CLI 退出码只有三种形状**（L55 起，`augmentor/cli/verdict.py` 是唯一出口）：
> `0` = 判决通过，或这条命令压根不判负；`1` = 判决未通过，**或**命令抛异常被 `main()`
> 翻译成 `错误: …` + `1` ⇒ 同样是 1，靠 **stderr 有没有「错误:」** 分「判负」与「崩溃」；
> `2` = 参数用法错误（argparse）。校验形命令（`validate` / `validate-config` /
> `dependency --action validate` / `health-gate`）判负即 `1`；报告形命令（`quality-report` /
> `audit` / `check-leakage` / `doctor` / `auto-test` / `migrate`）**默认恒 0**，加 `--gate`
> 才把各自的判决位（`overall_passed` / `ready` / `is_clean` / `all_required_present` /
> 失败用例数 / 失败迁移条数）翻译成退出码。哪些命令接了这套口径由
> `tests/integration/test_cli_verdict_wiring.py` 从 **parser 声明与 handler 源码双向推导**
> 对账（声明 `--gate` 的命令 == handler 里真传 `enforce=args.gate` 的；源码出现
> `verdict_exit(` == 子命令 help 里宣称「退出码」的），不抄清单。
>
> **编码不再参与退出码**（L56 起）：CLI 入口把 stdout / stderr 的错误处理器从 `strict` 换成
> `replace`，产品侧文本读写显式带 `encoding=` ⇒ 用户数据里有 emoji（或任何当前 locale 编不出
> 的字符）时命令照样跑完，那个字符落成一个 `?`、JSON 输出仍可 `json.loads`。上面那句
> 「`1` = 崩溃」从此只对应真异常，不再对应编码事故；能编码的字符逐字节不变。

> **3.0 破坏性变更（命令面）**
>
> 1. 旧的 `*-enhanced` / `*-data` / `version-control` 命令名已**彻底移除**
>    （此前会打印弃用提示并自动映射）。传旧名会被解析器直接拒绝（退出码 2）。
> 2. `--enhanced` 开关本身也已**移除**。它曾经只是「同一能力的两种实现」的
>    选择器：不影响能力，只影响走哪条代码路径。现在 8 对命令各自合并为一套
>    实现，落败侧独有的能力已并进幸存实现：
>
>    | 命令 | 实现 | 并入的独有能力 |
>    | --- | --- | --- |
>    | `export` | `Exporter`（`ExportFormat` 全量格式，含 `raw`） | 单文件模式、`--max-items` / `--shuffle` / `--seed` |
>    | `clean` | 规则式 `DatasetCleaner` | 旧 `DataCleaner` 的噪声清除（`remove_urls` / `remove_html_tags` / `remove_control_chars` 三条规则），旧 `--no-url-removal` → `--rules` 里去掉 `remove_urls` |
>    | `analyze` | `analytics.DatasetAnalyzer` | 旧 `pipeline.analyze_dataset` 的 `coverage_analysis` / `statistics` / `dedup_report` 三段 |
>    | `stats` | `statistics.DatasetStatisticsCalculator` | —（本就是旧 `get_statistics` 的严格超集） |
>    | `visualize` | 报告模式 + 图表模式 | 两种模式并存（由 `--output` 是否给出决定） |
>    | `compare` | `compare_enhanced`（重叠度） | 旧 `comparison.DatasetComparator` 的质量 / 长度 / 词汇对比与获胜方结论，`--name-a` / `--name-b` |
>    | `search` | `EnhancedSearcher` | `ngram` 方法（已移植进 `EnhancedSearcher`） |
>    | `version` | `DatasetVersionManager` | `rollback`（映射到 `set_current_version`）、`history`（新增操作日志 `history.jsonl`）、`delete` |
>
>    3. **stdout 契约不变**：报告型命令的 stdout 仍是机器可读的——`clean` /
>    `analyze` / `stats` 为 JSON，`compare` 为 markdown 摘要，`search` 为
>    「摘要 + 条目 JSON 列表」。`--output` 只把同一份内容落盘，提示语写 stderr，
>    不掺进 stdout。
>
>    另外：`version` 的 `diff` 并入 `compare`。**`stats` 的键名有变**：合并后
>    输出 `statistics.DatasetStatisticsCalculator.to_dict()` 的形状
>    （`total_items` + 嵌套的 `field_statistics`），不再是旧
>    `dataset_ops.get_statistics` 的顶层 `total` / `avg_length` / `min_length` /
>    `max_length` / `unique_instructions`——后者的信息是前者的子集。
>
> `quality` 与 `quality-report` 未合并：前者筛数据、后者出报告，是两种能力。

### 高级功能

```bash
# 版本管理
python cli.py version --action list
python cli.py version --action create --input data.json

# 可视化
python cli.py visualize --input data.json --output-dir visualizations/

# 质量基准
python cli.py benchmark --input data.json --save-baseline

# RAG 格式转换
python cli.py rag --input data.json --output rag_data.json --format llamaindex
```

## 配置说明

配置文件 `config.yaml` 包含所有可配置项：

```yaml
# 模型配置
models:
  default: ernie
  ernie:
    type: baidu
    api_key: ${BAIDU_API_KEY}
    # ...

# 增强配置
augmentation:
  variants_per_seed: 5
  num_threads: 40

# 质量配置
quality:
  enabled: true
  threshold: 0.6
```

## 开发指南

### 运行测试

```bash
python -m pytest tests/ -v
```

### 代码覆盖率

```bash
python -m pytest tests/ --cov=augmentor --cov-report=html
```

## 注意事项

- 模型 API 有调用频率限制和费用，请合理控制并发数
- 日志默认不落文件、WARNING 档进控制台；想看进度在 `config.yaml` 写 `logging.level: INFO`，想落文件写 `logging.file`
- 原始种子数据包含业务敏感信息，请勿对外泄露

## 文档

详细文档已汇总到仓库根 `docs/projects/augmentor/`（2026-10-14 从本项目的 `docs/` 迁出）：
- [API 文档](../docs/projects/augmentor/03-API文档.md)
- [架构文档](../docs/projects/augmentor/02-架构.md)
- [部署文档](../docs/projects/augmentor/10-部署指南.md)
- [常见问题（FAQ）](../docs/projects/augmentor/12-常见问题.md)
