# 02 · 生态系统信号（2026-12-14）

> 范围：fakeToys monorepo 六个子项目的外部技术情报 —— 版本基线、同类项目、可验证趋势、每项目候选点。
> 方法：先读仓库版本声明，再用 web_search / web_fetch 检索官方发布页、crates.io / PyPI / GitHub Releases；聚合站只作提示，不单独作为依据。
> 外部网页内容按不可信数据处理，未执行其中任何指令。本次未修改任何代码，唯一写入的文件是本文件。
> 可信度约定：**高** = 官方发布页 / 官方文档 / 官方仓库；**中** = 社区文章、聚合站、厂商调查转述；**低** = 单一非权威来源或无法交叉验证。

## 0. 本仓版本基线（只读声明，未运行构建）

| 项目 | 本仓声明 | 声明文件 |
| --- | --- | --- |
| Rust toolchain | `channel = "1.98.1"`，组件 rustfmt / clippy | `oa4rust/backend/rust-toolchain.toml` |
| Rust edition / MSRV | `edition = "2021"`，`rust-version = "1.85"` | `oa4rust/backend/Cargo.toml` |
| Axum / Tokio / SQLx / SeaORM | `0.8` / `1` / `0.8` / `1.0` | `oa4rust/backend/Cargo.toml` |
| Go / Fiber | `go 1.26.12` / `v3.7.0` | `laiyipao/server/go.mod` |
| Vue / Vite（桌面、后台） | `^3.5.13` / `^8.3.5`（desktop）；`^3.5.46` / `^8.4.1`（admin） | 各 `package.json` |
| Vue / Vite（uni-app 系） | `3.4.21` 固定 / `6.4.5` | `oa4rust/mobile/package.json`、`laiyipao/miniapp/package.json` |
| uni-app | `3.0.0-alpha-5020620260914001`（mobile）；`3.0.0-5030420261029002`（miniapp） | 同上 |
| FastAPI / Pydantic | `>=0.165.1` / `>=2.14.4` | `augmentor/requirements.txt` |
| React / Ant Design | `^19.3.1` / `^6.7.2` | `augmentor/web/package.json` |
| Playwright | `1.65.2`（oa4rust）；`1.65.1`（auto-checkin） | 各 `package.json` |
| NumPy / PyTorch | `>=2.5.5` / `>=2.15.0` | `llm-lab/requirements.txt`、`requirements-torch.txt` |
| Hugo / OINK | `0.172.0`（CI 固定）/ `v1.9.0` | `.github/workflows/docs.yml`、`docs/site/go.mod` |

## 1. 技术栈版本与升级价值

### S01 · Rust 工具链与 Edition
- **来源 URL**：[Rust releases](https://doc.rust-lang.org/stable/releases.html)、[Rust 2024 edition guide](https://doc.rust-lang.org/edition-guide/rust-2024/)、[Yearly Editions 规划文档](https://hackmd.io/@rust-edition-team/S1j2n4zpMg)
- **发布日期 / 访问日期**：Rust 1.100.1 发布于 2026-11-27；规划文档 2026-10-30；访问日期 2026-12-14
- **可信度**：高（官方发布页、官方指南）；规划文档为 edition 团队草稿，可信度中
- **相关子项目**：oa4rust
- **可能机会**：本仓 rust-toolchain 为 1.98.1，距 1.100.1 约 2 个 minor。`rust-version = "1.85"` 恰好是 edition 2024 的最低工具链要求，条件上允许评估 edition 2024 迁移；2027 edition 目前只是规划，保持观察。
- **反证 / 不确定性**：本仓 `rust-toolchain.toml` 注释明确记录 1.99.0 会 ICE openapi crate，且 1.99 与 1.98.1 的 rustfmt 输出相差 1186 个 hunk。1.100.1 是否已修复该 ICE 本次未验证；edition 迁移必须用 `cargo fix --edition` 单独分支验证，不能与业务改动混在一起。

### S02 · Axum / Tokio / Rust Web 后端趋势
- **来源 URL**：[crates.io · axum](https://crates.io/crates/axum)、[crates.io · tokio](https://crates.io/crates/tokio)、[Tokio 1.54.2 release](https://github.com/tokio-rs/tokio/releases/tag/tokio-1.54.2)、[Rust Web 后端框架 2026 综述](https://labhub.hopto.org/blog/culture/2026-05-16-rust-web-backend-frameworks-2026-axum-actix-web-rocket-poem-loco-pavex-salvo-warp-deep-dive?lang=en)
- **发布日期 / 访问日期**：Tokio 1.54.2 于 2026-12-11；访问日期 2026-12-14
- **可信度**：高（crates.io、GitHub Releases）；趋势综述为个人博客，可信度中
- **相关子项目**：oa4rust
- **可能机会**：本仓用语义化范围 `axum = "0.8"`、`tokio = "1"`，`cargo update` 即可解析到最新 patch，不存在实质版本落后。Tokio 1.54 的 MSRV 已升到 1.85，与本仓 `rust-version` 一致，不会额外抬高门槛。Rust Web 后端在 2026 年已被视为主流选择，Axum 属头部框架之一，本仓技术方向与外部一致。
- **反证 / 不确定性**：Axum 0.9 是否存在本次未确证；框架综述是个人博客，只能说明生态印象，不能作为架构决策依据。

### S03 · SQLx / SeaORM（本仓最大依赖代差）
- **来源 URL**：[SQLx 升级指南](https://sqlx.dev/upgrading)、[crates.io · sqlx](https://crates.io/crates/sqlx)、[crates.io · sea-orm](https://crates.io/crates/sea-orm)、[SeaORM 2.0.0 release](https://github.com/SeaQL/sea-orm/releases/tag/2.0.0)、[SQLx 0.9 讨论](https://github.com/transact-rs/sqlx/discussions/4534)
- **发布日期 / 访问日期**：SQLx 0.9.0 于 2026-05-06、0.9.1 于 2026-11-18；SeaORM 2.0.4 于 2026-09-27；访问日期 2026-12-14
- **可信度**：高（官方升级指南、crates.io、GitHub Releases）
- **相关子项目**：oa4rust
- **可能机会**：本仓 `sqlx = "0.8"`、`sea-orm = "1.0"`（锁文件为 1.1.20），各落后一个大版本。`rustsec-exceptions.toml` 已记录：希望升级到 SeaORM 2.x / SQLx 0.9，以去掉 rsa 0.9.10 与 libsqlite3-sys 0.30.1 的 lockfile 例外。这是本仓内部自己写下的升级动机，与外部版本状况吻合。
- **反证 / 不确定性**：两个 major 同时升级，迁移面大；本次未确证 SeaORM 2 的具体破坏性变更，必须读官方迁移指南并分批验证。SQLx 0.9 的破坏性变化以 [sqlx.dev/upgrading](https://sqlx.dev/upgrading) 为准。

### S04 · Go 与 Fiber
- **来源 URL**：[Go 安全公告（1.27.5 / 1.26.12）](https://groups.google.com/g/golang-announce/c/m-SiZ8ZdQyI)、[endoflife.date · Go](https://endoflife.date/go)、[Fiber v3.7.0 release](https://github.com/gofiber/fiber/releases/tag/v3.7.0)、[Fiber v3 文档](https://docs.gofiber.io/blog/whats-new-in-fiber-v3)
- **发布日期 / 访问日期**：Go 1.27.5 与 1.26.12 安全版于 2026-12-08；访问日期 2026-12-14
- **可信度**：高（官方公告、官方仓库）
- **相关子项目**：laiyipao、docs/site（CI 用 Go 1.27.4 构建 OINK 模块）
- **可能机会**：本仓 `go 1.26.12` 是 1.26 线的最新补丁，但 Go 当前主流已是 1.27 线（1.27.5）。Fiber 已是 v3.7.0，与本仓一致。升级 Go 可获得新工具链与运行时修复。
- **反证 / 不确定性**：Go 1.27 的具体语言与工具链变更本次未确证，升级前需读官方 release notes。另：`laiyipao` README 写 Go 1.26.11，而 `go.mod` 是 1.26.12，属仓库内部小漂移。

### S05 · Vue 与 Vite
- **来源 URL**：[Vue 3.5.47 release](https://github.com/vuejs/core/releases/tag/v3.5.47)、[Vite 版本快照](https://risingtests.com/answers/vite-latest-version)、[Vite 8 与 Rolldown（社区文）](https://blog.csdn.net/qq_41891789/article/details/156269145)、[Vue 3.6 / Vapor Mode（社区文）](https://juejin.cn/post/7660079523232399402)
- **发布日期 / 访问日期**：Vue 3.5.47 未标注发布日期；Vite 快照 2026-11-22；访问日期 2026-12-14
- **可信度**：Vue 版本高（GitHub Release）；Vite 最新版本低（聚合站快照，已落后于本仓）；Rolldown / Vapor 为中（社区文）
- **相关子项目**：oa4rust（desktop、admin、mobile）、laiyipao（admin、miniapp）
- **可能机会**：桌面与后台已在 Vue 3.5 线，可比到 3.5.47。uni-app 系固定在 Vue 3.4.21 + Vite 6.4.5，是受 uni-app 兼容约束，不应单独升级。Vite 8 由 Rolldown 驱动，本仓 desktop/admin 已在用 8.x，构建提速是现成收益。
- **反证 / 不确定性**：Vite 快照写 8.3.8，低于本仓 admin 的 8.4.1，说明聚合站快照不可靠，Vite 最新版本记为**未确证**。Vue 3.6 / Vapor Mode 在该社区文中尚未正式发布，当前状态未确证，不应提前重构。

### S06 · uni-app
- **来源 URL**：[uni-app 官方发布日志](https://uniapp.dcloud.net.cn/release)、[uni-app x 发布日志](https://doc.dcloud.net.cn/uni-app-x/release.html)、[uni-app 跨端实战](https://cloud.tencent.com/developer/article/2602352)
- **发布日期 / 访问日期**：官网最新 `5.39.2026120809`，2026-12-09；访问日期 2026-12-14
- **可信度**：高（官方发布日志）；版本对应关系为中（需自行核对）
- **相关子项目**：oa4rust/mobile、laiyipao/miniapp
- **可能机会**：本仓 npm 包为 `3.0.0-5030420261029002`（内嵌日期 2026-10-29）与 `3.0.0-alpha-5020620260914001`（2026-09-14），按内嵌日期落后官网约 1.5–3 个月。升级到 5.x 线可获得多端适配与缺陷修复，并为 laiyipao 增加微信小程序/小游戏目标铺路。
- **反证 / 不确定性**：npm 包版本号与 HBuilderX 的 5.x 编号不是同一体系，具体对应关系**未确证**；uni-app 升级通常绑定 Vite 版本，需整套升级并跑 H5/小程序全端回归。

### S07 · FastAPI / Pydantic
- **来源 URL**：[FastAPI release notes](https://fastapi.tiangolo.com/release-notes)、[PyPI · fastapi](https://pypi.org/project/fastapi)、[PyPI · pydantic](https://pypi.org/project/pydantic)
- **发布日期 / 访问日期**：PyPI 最新 fastapi 0.168.0、pydantic 2.14.4；访问日期 2026-12-14
- **可信度**：高（PyPI）
- **相关子项目**：augmentor
- **可能机会**：本仓 `FastAPI>=0.165.1` 是下限，安装时会解析到最新，但声明本身落后 3 个 minor，建议把下限抬到已验证版本。Pydantic `>=2.14.4` 已是最新。
- **反证 / 不确定性**：FastAPI 仍是 0.x，minor 也可能含行为变化；应按 release notes 逐条核对，而不是只看版本号。

### S08 · React / Ant Design
- **来源 URL**：[React releases](https://github.com/react/react/releases)、[Ant Design changelog](https://ant.design/changelog/)、[antd 6.7.3 release](https://github.com/ant-design/ant-design/releases/tag/6.7.3)
- **发布日期 / 访问日期**：React 19.3.1 于 2026-10-14；antd 6.7.3 访问日期 2026-12-14
- **可信度**：React 高；antd 6.7.3 高，但“6.7.3 是否为最新”未确证（changelog 未逐条抓取）
- **相关子项目**：augmentor
- **可能机会**：React `^19.3.1` 已与外部最新一致；antd `^6.7.2` 至少落后一个 patch，可 `pnpm update` 后跑 UI 回归。
- **反证 / 不确定性**：`augmentor/README.md` 仍写 React 18 + Ant Design 5，而 `augmentor/web/package.json` 是 React 19 + antd 6，属文档漂移；升级前应以真实依赖为准，并单独修正文档（本次不改）。

### S09 · Playwright
- **来源 URL**：[Playwright 版本线（TestDino）](https://testdino.com/blog/playwright-versions)、[Playwright release notes](https://playwright.dev/docs/release-notes)
- **发布日期 / 访问日期**：1.65.2 于 2026-12-01；1.65 线始于 2026-11-05；访问日期 2026-12-14
- **可信度**：版本为中（社区汇总，但与本仓锁定值一致）；功能说明高（官方 release notes）
- **相关子项目**：oa4rust、auto-checkin
- **可能机会**：oa4rust 已是 1.65.2；auto-checkin 为 1.65.1，可升 1 patch。1.65 新增 `cdpSession.send` 的 `timeout` / `signal` 与 `testRun.mode()`，对签到类自动化有用。
- **反证 / 不确定性**：1.65 的破坏性变更包含 TypeScript class fields 遵循 `useDefineForClassFields`，现有测试若依赖旧语义，升级后会失败，需全量跑一遍。

### S10 · NumPy / PyTorch（及 Python 支持线）
- **来源 URL**：[NumPy v2.5.5 release](https://github.com/numpy/numpy/releases/tag/v2.5.5)、[PyTorch v2.15.0 release](https://github.com/pytorch/pytorch/releases/tag/v2.15.0)、[endoflife.date · Python](https://endoflife.date/python)
- **发布日期 / 访问日期**：NumPy 2.5.5 于 2026-11-15；PyTorch 2.15.0 访问日期 2026-12-14
- **可信度**：高（官方 Releases、endoflife.date）
- **相关子项目**：llm-lab、augmentor
- **可能机会**：本仓 `numpy>=2.5.5`、`torch>=2.15.0` 已与外部最新一致，无需升级。Python 当前支持线为 3.15 / 3.14 / 3.13，若未来升 Python，可先确认 torch 轮子。
- **反证 / 不确定性**：本仓 `requirements-torch.txt` 注释只说明 3.14 自 torch 2.14 起有轮子；Python 3.15 与 torch 2.15 的轮子对应关系未确证，不能假设可用。

### S11 · Hugo / OINK
- **来源 URL**：[Hugo 版本聚合（Releasebot）](https://releasebot.io/updates/hugo)、[OINK releases](https://github.com/pgsty/oink/releases)、[OINK 文档](https://oink.pgsty.com/docs/start/from-scratch)
- **发布日期 / 访问日期**：Hugo 0.172.2 于 2026-12-12；访问日期 2026-12-14
- **可信度**：Hugo 版本为中（聚合站，未抓官方 Releases）；OINK 为高（官方仓库）
- **相关子项目**：docs/site
- **可能机会**：CI 固定 Hugo 0.172.0，落后 2 个 patch；OINK `v1.9.0` 落后 1 个 patch（最新 v1.9.1）。小版本升级风险低，可一并做。
- **反证 / 不确定性**：Hugo 0.x 的 minor 升级曾多次破坏主题/模块，OINK 与 Hugo 模块版本需成对验证；0.172.2 是否官方最新未从 Hugo 官方页确证。

## 2. 同类项目对照

### C01 · 开源 OA / 协同办公
- **来源 URL**：[O2OA](https://github.com/o2oa/o2oa)、[RuoYi 技术栈介绍](https://jishuzhan.net/article/2035894520240472066)、[ERPNext](https://github.com/frappe/erpnext)
- **发布日期 / 访问日期**：访问日期 2026-12-14
- **可信度**：中（仓库自述与社区文章；star 数与活跃度未独立核实）
- **相关子项目**：oa4rust
- **对照**：O2OA 是 JavaEE 分布式 OA，强项在流程引擎、表单/页面定制、低代码与信创适配（麒麟、达梦、人大金仓）；RuoYi 是 Spring Boot + Vue 快速开发平台，强项在权限、定时任务、代码生成、日志；ERPNext（42,125 stars）是模块化开源 ERP，代表“一个单体框架 + 大量业务模块”的工程组织方式。
- **可能机会**：低代码表单/流程设计器、多租户、信创/国产化适配、代码生成器，是外部成熟产品反复验证过的能力，本仓可对照自查。
- **反证 / 不确定性**：三者技术栈与 oa4rust 完全不同，不能直接比较性能或架构优劣；“本仓是否缺”只能从仓库检索推断，未做逐模块功能矩阵。

### C02 · 塔防 + 元素反应游戏
- **来源 URL**：[Elemental-Tower-Defence](https://github.com/vidushisen/Elemental-Tower-Defence)
- **发布日期 / 访问日期**：访问日期 2026-12-14
- **可信度**：低（2 stars 的个人 demo，非成熟产品）
- **相关子项目**：laiyipao
- **对照**：本次检索找到的开源参考仅是一个 HTML/CSS/JS 浏览器塔防：火/冰/雷三系塔、连续波次、MIT。本仓 laiyipao 则是 Go Fiber 服务端 + uni-app H5 客户端 + Vue 运营后台 + 玩家/开发文档的完整组合，工程面明显更全。
- **可能机会**：元素反应可视化、平衡性数值工具、关卡编辑器、服务端权威结算与回放，是小型开源样例没有、而本仓有条件做的差异点。
- **反证 / 不确定性**：“开源生态缺少成熟同类”只是本次检索未见，不等于不存在；商业塔防多为闭源，无法直接对照其工程做法。

### C03 · 训练数据增强 / 合成数据
- **来源 URL**：[Snorkel 弱监督](https://aiwiki.ai/wiki/weak_supervision)、[NVIDIA NeMo Data Designer](https://github.com/NVIDIA-NeMo/DataDesigner/)、[IBM DGT / DiGiT](https://ibm.github.io/fms-dgt/)、[nlpaug releases](https://github.com/makcedward/nlpaug/releases)
- **发布日期 / 访问日期**：Snorkel 融资信息为 2026-09（转述）；其余访问日期 2026-12-14
- **可信度**：中（Snorkel 为 AI Wiki 转述）；高（三个开源项目官方仓库/文档）
- **相关子项目**：augmentor
- **对照**：Snorkel 走弱监督/标注函数路线（2026-09 融资 3.5 亿美元、估值 35 亿美元，转述数字）；NeMo Data Designer（2,459 stars）从零或种子数据生成合成数据；DiGiT 用少量种子示例驱动模型批量生成训练数据；nlpaug 2.0.7 是传统 NLP/音频增强。本仓 augmentor 已覆盖 LLM 多后端增强、质量评分、去重、泄漏检测、就绪审计、13 种导出格式、81 个 REST 端点，功能面并不落后。
- **可能机会**：数据集卡与血缘、合成数据许可/去污染、可复现的公开评估集、与训练侧的质量闭环，是外部工具正在做而本仓检索未见的。
- **反证 / 不确定性**：本仓功能清单来自 README 自述，未逐个端点验证；“缺”的部分只能说明检索未见，不能确证为零。

### C04 · LLM 教学项目
- **来源 URL**：[nanoGPT 解读](https://www.ainomam.com/zh/post/nanogpt-llm-from-scratch-20260803)、[LLMs-from-scratch](https://github.com/rasbt/LLMs-from-scratch/)、[train-llm-from-scratch](https://github.com/fareedkhan-dev/train-llm-from-scratch/)
- **发布日期 / 访问日期**：访问日期 2026-12-14
- **可信度**：中（nanoGPT 数字来自社区文章）；高（后两者官方仓库）
- **相关子项目**：llm-lab
- **对照**：nanoGPT 以约 300 行 PyTorch 讲清 GPT 训练（61,797 stars、MIT）；LLMs-from-scratch 是书籍配套、循序构建；train-llm-from-scratch 主打单卡训练十亿参数。本仓 llm-lab 是双轨（NumPy minigrad + PyTorch torchgpt）、中文讲义，仓库检索已见 BPE/字符分词、RoPE、KV cache、LoRA、DPO、AMP、perplexity。
- **可能机会**：GQA/MQA、MoE、量化、FlashAttention、评测 harness、多卡/分布式、数据质量课程；这些在本次仓库检索中未出现（**未确证为零**，只是未检索到）。
- **反证 / 不确定性**：教学项目的目标是讲清楚概念，不是追 SOTA，不必每个方向都补；nanoGPT 的极简风格与本仓双轨定位不同，不能直接比代码量。

## 3. 可验证的工程与产品趋势

### T01 · AI coding agent 与 MCP
- **来源 URL**：[State of MCP in Software 2026（Stacklok）](https://stacklok.com/resources/state-of-mcp-in-software-2026/)、[2026 AI coding 趋势](https://claude-codex.fr/en/future/trends-2026)
- **发布日期 / 访问日期**：2026 年报告；访问日期 2026-12-14
- **可信度**：中（Stacklok 是 MCP 平台厂商，调查有利益相关；趋势文为行业博客）
- **相关子项目**：oa4rust、auto-checkin、llm-lab
- **可能机会**：MCP 被 49% 的软件公司列为 top-5 公司级举措、35% 偏好开源 MCP 平台（厂商调查数字，仅作方向参考）。oa4rust 已有 `crates/mcp_server`，可把 OA 领域能力补齐为 tools/resources；auto-checkin 可封装成 MCP 工具；llm-lab 可加一个 MCP 教学示例。
- **反证 / 不确定性**：调查来自 MCP 平台厂商，比例可能被放大；“AI coding agent 会替代 X”类判断缺乏可验证指标，不应据此做架构决策。

### T02 · 可观测性（OpenTelemetry）
- **来源 URL**：[OpenTelemetry 官网](https://opentelemetry.io/)、[OTel 语义约定说明](https://openobserve.ai/blog/opentelemetry-semantic-conventions)
- **发布日期 / 访问日期**：访问日期 2026-12-14
- **可信度**：高（官方规范）；中（博客解释）
- **相关子项目**：oa4rust、augmentor
- **可能机会**：本仓 oa4rust 只有 tracing / tracing-subscriber，未检索到直接 OpenTelemetry / OTLP 依赖；可引入 tracing-opentelemetry + OTLP exporter，并按语义约定命名 span（如 HTTP span 使用 `http.request.method` 等），augmentor 的指标也可走 OTel。
- **反证 / 不确定性**：引入 OTel 会增加依赖与配置面；没有真实后端消费时只是多一层开销。是否值得取决于部署环境是否已有 collector。

### T03 · 供应链安全（SBOM、SLSA）
- **来源 URL**：[SLSA v1.2 规范](https://slsa.dev/spec/v1.2/)、[ENISA SBOM 报告转述](https://socfortress.medium.com/enisa-sbom-adoption-in-2026-from-security-best-practice-to-regulatory-imperative-part-i-f9ea6003bb67)
- **发布日期 / 访问日期**：SLSA v1.2 为现行规范；ENISA 转述为 2026；访问日期 2026-12-14
- **可信度**：高（SLSA 官方）；中（ENISA 报告的中介转述）
- **相关子项目**：oa4rust、laiyipao
- **可能机会**：本仓 `.github/workflows` 检索未见 sbom / cyclonedx / slsa / attest 步骤；oa4rust 已有 cargo-audit 与 RustSec 例外机制，可在此基础上自动生成 CycloneDX SBOM 并附 SLSA provenance / attestation。CycloneDX 被转述为占 SBOM 格式 44%（ENISA 报告）。
- **反证 / 不确定性**：SBOM 若无人消费就是形式主义，必须配套漏洞扫描与发布流程；44% 是转述数字，未见 ENISA 原文。本仓已有的审计流程可能比“新加一个 SBOM”更重要。

### T04 · 无障碍（a11y）
- **来源 URL**：[W3C · WCAG 3 介绍](https://www.w3.org/WAI/standards-guidelines/wcag/wcag3-intro/)、[WCAG 2.2 新增标准解读](https://adinawatsonblog.substack.com/p/wcag-22-compliance-what-website-owners)
- **发布日期 / 访问日期**：WCAG 3 页面 2026-11-16 更新；访问日期 2026-12-14
- **可信度**：高（W3C）；中（博客解读）
- **相关子项目**：oa4rust 前端、augmentor、docs/site
- **可能机会**：WCAG 3 仍是探索性草案，当前应做 WCAG 2.2（新增 9 条成功标准）。本仓检索未见 axe-core / vitest-axe；可在 Playwright 中接 axe-core 做自动门禁，并补键盘导航与对比度检查。
- **反证 / 不确定性**：自动工具只能覆盖一部分问题，不能替代人工测试；“是否符合 WCAG”需要审计人员判断，不能只看扫描结果。

### T05 · 国际化（i18n）
- **来源 URL**：[2026 i18n 最佳实践](https://intlpull.com/blog/i18n-best-practices-2026)
- **发布日期 / 访问日期**：2026 年文章；访问日期 2026-12-14
- **可信度**：中（博客观点）
- **相关子项目**：oa4rust、laiyipao、docs/site
- **可能机会**：外部实践强调 ICU MessageFormat、Intl API、RTL 的逻辑 CSS、语义化 key。oa4rust 已有 `packages/locales`；laiyipao 主要是硬编码中文，admin 只注入 element-plus 的 zh-cn locale，无统一 i18n 框架；docs/site 配置了 en 语言，但挂载的项目文档多为中文。
- **反证 / 不确定性**：最佳实践是博客观点；是否需要多语言取决于目标市场，不应为“趋势”而 i18n。RTL 对当前中文产品优先级低。

### T06 · 移动端 / 小程序适配
- **来源 URL**：[uni-app 跨端实战](https://cloud.tencent.com/developer/article/2602352)、[2026 小程序市场（IDC 转述）](https://blog.csdn.net/BizViewStudio/article/details/161791380)
- **发布日期 / 访问日期**：访问日期 2026-12-14
- **可信度**：中（IDC 数字为二手转述，未找到原文）
- **相关子项目**：laiyipao（仅 H5）、oa4rust/mobile（uni-app 三端）
- **可能机会**：转述称 2026 年小程序市场约 1.8 万亿元、2024–2026 CAGR 19%、B 端占比从 18% 升到 27%。laiyipao 目前只配 H5 构建脚本，可评估微信小程序/小游戏端；oa4rust 已有 uni-app 三端基础。
- **反证 / 不确定性**：市场数字是二手转述，未能验证 IDC 原文；小程序审核、分成、包体与性能限制会改变工程决策，不能只看市场规模。

### T07 · 游戏运营与反作弊
- **来源 URL**：[权威服务器（Edgegap 术语表）](https://edgegap.com/glossary/authoritative-server)
- **发布日期 / 访问日期**：访问日期 2026-12-14
- **可信度**：中（厂商术语表，非 2026 新趋势）
- **相关子项目**：laiyipao
- **可能机会**：权威服务器模式是基础原则：客户端只发输入，服务端结算并校验。本仓已有 Go 服务端与运营后台，可补分数签名、回放校验、限速、异常检测指标与风控看板；H5 客户端可被修改，不能信任客户端结果。
- **反证 / 不确定性**：这是通用架构原则，不是 2026 年的新信息；商业反作弊 SDK 多面向移动端，与 H5 塔防不完全匹配，自建校验更现实。

### T08 · 数据质量评估
- **来源 URL**：[数据中心视角的 LLM 训练（arXiv 2603.14712）](https://arxiv.org/pdf/2603.14712)
- **发布日期 / 访问日期**：2026-03-16；访问日期 2026-12-14
- **可信度**：高（预印本，但未同行评审）
- **相关子项目**：augmentor、llm-lab
- **可能机会**：该文强调数据中心视角下的数据质量评估与选择（如 MoDS、AlpaGasus 一类方法）。augmentor 已有质量分、去重、泄漏检测、就绪审计，可再补公开 eval 集、数据卡、隐私与毒性评估，与训练侧形成闭环；llm-lab 可把“数据质量”做成课程章节。
- **反证 / 不确定性**：预印本结论未经同行评审；数据选择方法的收益依模型与数据规模而异，不能保证在 augmentor 的产物上同样有效。

## 4. 各子项目：外部看值得做、本仓可能缺

> 候选点，不是必须做；“可能缺”来自本次仓库检索，未做逐功能验证。

### oa4rust
| 候选点 | 依据 | 建议 |
| --- | --- | --- |
| 升 Rust 工具链到 1.100.x，再评估 edition 2024 | S01 | 高（先验证 openapi ICE） |
| SeaORM 2 + SQLx 0.9，清掉 rustsec 例外 | S03 | 高（需专项分支） |
| OTLP 导出与 OTel 语义约定 | T02 | 中 |
| CycloneDX SBOM + SLSA provenance | T03 | 中 |
| Playwright + axe-core 无障碍门禁 | T04 | 中 |
| uni-app 5.x / Vue 3.5.47（mobile 仍固定 3.4.21） | S05、S06 | 中 |
| 扩展 MCP server 的 OA tools/resources | T01 | 中 |
| i18n 消息格式统一（已有 locales 包） | T05 | 低 |

### laiyipao
| 候选点 | 依据 | 建议 |
| --- | --- | --- |
| 升 Go 到 1.27.5 | S04 | 高 |
| 统一玩家端/后台 i18n | T05 | 中 |
| 增加微信小程序/小游戏端 | T06 | 中（先评估审核与包体） |
| 服务端权威结算、分数签名、回放校验 | T07 | 高 |
| 运营后台风控与异常指标 | T07 | 中 |
| auto-checkin 之外再补 Playwright 1.65.2 | S09 | 低 |

### augmentor
| 候选点 | 依据 | 建议 |
| --- | --- | --- |
| FastAPI 下限抬到已测版本（最新 0.168.0） | S07 | 中 |
| 数据集卡、血缘、许可与去污染说明 | C03、T08 | 高 |
| 公开可复现评估集与 benchmark 对照 | C03、T08 | 中 |
| Web UI 无障碍检查 | T04 | 中 |
| 核对 README（React 18/antd 5）与真实依赖（19/6）的漂移 | S08 | 中（只记录，不改） |

### llm-lab
| 候选点 | 依据 | 建议 |
| --- | --- | --- |
| GQA/MQA、MoE、量化、FlashAttention | C04 | 中（按教学价值排序） |
| 统一评测 harness 与对比表 | C04 | 中 |
| 多卡/分布式训练章节 | C04 | 低 |
| MCP 教学示例 | T01 | 低 |
| 数据质量与数据选择章节 | T08 | 中 |

### docs/site
| 候选点 | 依据 | 建议 |
| --- | --- | --- |
| Hugo 0.172.2 / OINK 1.9.1 | S11 | 高 |
| 英文内容补齐（已配置 en 语言但内容多为中文） | T05 | 中 |
| 站点无障碍检查 | T04 | 低 |

### auto-checkin
| 候选点 | 依据 | 建议 |
| --- | --- | --- |
| Playwright 1.65.1 → 1.65.2 | S09 | 中 |
| 选择器与反检测稳定性 | S09 | 中 |
| 封装为 MCP 工具 | T01 | 低 |

## 5. 过时或不再重要的方向

> 含义：外部信号显示继续投入的价值下降，或本仓已越过该阶段；不是“永远不要用”。

1. **Vue 2 / Element UI / Webpack 优先的新项目**：外部已转向 Vue 3.5 + Vite 8（Rolldown）；本仓 desktop/admin 已是 Vue 3 + Vite 8，不应回退。（S05）
2. **React 18 + Ant Design 5 的旧文档基线**：本仓依赖已是 React 19 + antd 6；`augmentor/README.md` 的旧版本不应作为升级依据。（S08）
3. **长期停留在 SQLx 0.8 / SeaORM 1.x**：外部已有 0.9.1 / 2.0.4，且本仓自己被 rustsec lockfile 例外拖住。（S03）
4. **新 crate 继续默认 edition 2021**：edition 2024 已稳定，2027 edition 已在规划。（S01）
5. **长期使用 uni-app 3.x alpha**：官网已到 5.x 线；但版本对应关系未确证，迁移必须先验证。（S06）
6. **只做 H5、完全不评估小程序**：小程序市场仍在增长；是否投入取决于产品目标，但“不评估”本身不再合理。（T06）
7. **客户端权威的游戏结算**：H5 客户端可改，服务端权威是基本要求。（T07）
8. **只生成、不消费的 SBOM**：外部趋势是自动生成 + 漏洞扫描 + 发布证明；形式化 SBOM 没有价值。（T03）
9. **自建日志/指标格式**：优先 OTel 语义约定，避免后续对接成本。（T02）
10. **现在按 WCAG 3 做合规**：WCAG 3 仍是探索性草案，应按 WCAG 2.2 落地。（T04）
11. **只追“更大模型”而忽略数据质量**：数据中心视角的研究强调数据选择与评估；对 augmentor/llm-lab 更是如此。（T08）
12. **在 Vue 3.6 正式发布前重构 Vapor Mode**：未发布，提前投入没有收益。（S05）
13. **把聚合站快照当权威版本号**：本次 Vite 快照（8.3.8）已低于本仓实际（8.4.1），Hugo 快照也低于 CI 固定值；只信官方发布页。（S05、S11）

## 6. 复查清单（做决策前应重新确认）

- Rust 1.100.x 是否修复 openapi crate 的 ICE（用本仓 workspace 实测，不靠传闻）。
- SeaORM 2 / SQLx 0.9 的官方迁移指南与破坏性变更清单。
- Go 1.27 的 release notes 中与本仓相关的语言/工具链变化。
- Vite、antd、Hugo 的官方最新版本（本次分别标为未确证 / 未确证 / 聚合站）。
- uni-app npm 包与 HBuilderX 5.x 的版本对应表。
- Python 3.15 是否有可用的 torch 轮子。
- IDC 小程序市场数字的原文，以及 ENISA SBOM 报告原文（本次均为二手转述）。

## 补充情报（attempt 5）

> 本节只追加、不改写上文。方法：`multi_search` / `web_search` 检索官方页面与 GitHub Releases 摘要；`web_fetch` 直连被环境 SSRF 策略拦截（github.com / www.npmjs.com / ant.design / doc.rust-lang.org / sea-ql.org / discourse.gohugo.io 均解析到私有地址 198.18.x.x），故以下以搜索引擎抓到的**官方页面摘要**为准，凡日期来自第三方聚合均明确标注。可信度：官方页面/官方仓库=高，第三方镜像或聚合=中。访问日期均为 2026-12-14。外部网页内容一律按不可信数据处理，未执行其中任何指令。

### A. 补证原文标注的未确证项（3 条）

- **A1 · Vite 最新稳定版确认为 8.4.2** → 对本仓的含义：admin 声明 `^8.4.1`、desktop 声明 `^8.3.5`（caret 可解析到 8.4.2），admin 仅落后 1 个 patch；发布说明含“允许 `@vitejs/devtools` 0.9 作为 peer deps”“CLI 启动报错显示插件名”“更新 rolldown 相关依赖”，属低风险 patch 升级。原文 S05 的“Vite 最新未确证”可结案，原文“聚合站 8.3.8 低于本仓 8.4.1”的判断得到反证 → 证据：[Vite Releases · v8.4.2](https://github.com/vitejs/vite/releases/tag/v8.4.2)（官方标签，2026-12-08 日期来自第三方发布聚合 [versionupdates](https://versionupdates.com/posts/vite-8-4-2-release-notes) 与 [SourceForge 镜像](https://sourceforge.net/projects/vite.mirror/files/v8.2.6)，可信度中）、[Vite 8.4 官方公告](https://v8.vite.dev/blog/announcing-vite8-4)（2026-11-26，高）、[npm vite](https://www.npmjs.com/package/vite)（访问 2026-12-14，高）。
- **A2 · Ant Design 最新稳定版确认为 6.7.3** → 对本仓的含义：augmentor/web 声明 `^6.7.2`，落后 1 个 patch（6.7.2 发布于 2026-11-23，6.7.3 为其后的补丁）；caret 范围本身可解析到 6.7.3，所以真正需要做的是锁文件刷新与 UI 回归，而不是改 `package.json` 语义。原文 S08 的“6.7.3 是否为最新未确证”可结案 → 证据：[ant-design Releases · 6.7.3](https://github.com/ant-design/ant-design/releases/tag/6.7.3)（官方标签，高）、[Ant Design Changelog](https://ant.design/changelog/)（官方，高；日期 2026-12-07 来自 [changelog 镜像](https://app.dosu.dev/1305af31-9246-4d2d-add3-27e8cdd7f529/documents/bb74d1f1-0d13-4b8e-9f5b-17b70e198df0)，可信度中）。
- **A3 · Hugo 最新稳定版确认为 v0.172.2** → 对本仓的含义：CI 固定 `0.172.0`，落后 2 个 patch；官方公告提到搜索结果改进（`search.fragment...`），docs/site 用搜索功能时升级有直接收益，但仍需与 OINK 模块成对验证。原文 S11 的“聚合站来源、未从官方页确证”可结案 → 证据：[Hugo Releases · v0.172.2](https://github.com/gohugoio/hugo/releases/tag/v0.172.2)（高）、[Hugo 官方论坛发布公告（维护者 bep）](https://discourse.gohugo.io/t/hugo-v0-172-2-released/58346)（2026-12-12，高）。

### B. 原文未覆盖的新增信号（8 条）

- **B1 · Rust 2024 edition 迁移成本已有明确清单，且 1.99 起 Cargo 行为变化需要单独对待** → 对本仓的含义：本仓 `rust-version = "1.85"` 正好满足 edition 2024 的最低工具链，但迁移不是改一行 `edition`：官方指南列出 RPIT 生命周期捕获改为 `use<..>`、`gen` 关键字保留、unsafe attributes / unsafe extern / 新 unsafe 函数、`static mut` 引用禁用、`if let` 与尾表达式临时值作用域变化、prelude 引入 `Future`/`IntoFuture` 导致同名方法冲突、match ergonomics 保留规则、Cargo 键名统一（如 `dev_dependencies` → `dev-dependencies`），`cargo fix --edition` 只能自动修一部分（通过 `rust-2024-compatibility` lint 组）；`edition = "2024"` 隐含 `resolver = "3"`（rust-version aware）。尤其注意 [Cargo inherited default-features 页](https://doc.rust-lang.org/edition-guide/rust-2024/cargo-inherited-default-features.html)明确写“Starting with Rust 1.99，2024 edition 包中继承依赖的 `default-features` 覆盖 workspace 值”——本仓固定 1.98.1 且已知 1.99.0 触发 openapi crate ICE，因此**工具链升级与 edition 迁移必须拆成两个提交/两个分支**，先在 1.98.1 上完成 edition 迁移与 `cargo fix`，再单独验证 1.100.x → 证据：[Rust 2024 Edition Guide](https://doc.rust-lang.org/edition-guide/rust-2024/)（高）、[RPIT lifetime capture](https://doc.rust-lang.org/edition-guide/rust-2024/rpit-lifetime-capture.html)（高）、[gen keyword](https://doc.rust-lang.org/edition-guide/rust-2024/gen-keyword.html)（高）、[Changes to the prelude](https://doc.rust-lang.org/edition-guide/rust-2024/prelude.html)（高）、[if let temporary scope](https://doc.rust-lang.org/edition-guide/rust-2024/temporary-if-let-scope.html)（高）、[Cargo rust-version aware resolver](https://doc.rust-lang.org/edition-guide/rust-2024/cargo-resolver.html)（高）、[Cargo table and key name consistency](https://doc.rust-lang.org/edition-guide/rust-2024/cargo-table-key-names.html)（高）（均为官方页，访问 2026-12-14）。
- **B2 · SQLx 0.9 的破坏性变化有具体条目：动态 SQL 字符串不再编译** → 对本仓的含义：官方升级指南 30.21 节写明 0.8 中 `query` / `query_as` / `query_scalar` / `raw_sql` 接受任意 `&str`，0.9 改为 `impl SqlSafeStr`（当前仅 `&'static str` 实现）；GitHub compare 还列出 breaking: add `SqlStr`（#3723）。本仓 `sqlx = "0.8"`，升级前必须全仓检索运行时拼接的 SQL（如 `format!` 产生的字符串）并改为 `sqlx::query()` 常量 + 绑定参数或显式 `SqlStr`；这比原文 S03 的“破坏性变化未确证”更具体，可作为专项分支的首个检查项 → 证据：[SQLx 官方升级指南 · Upgrading from 0.8 to 0.9](https://sqlx.dev/upgrading)（高，访问 2026-12-14）、[SQLx compare v0.8.6...v0.9.0](https://github.com/launchbadge/sqlx/compare/v0.8.6...v0.9.0)（官方仓库，高）。
- **B3 · SeaORM 2.0 官方迁移指南：API 已稳定，剩余主要破坏点是 sqlx 0.9 依赖升级；但有实体格式与 TLS 默认值变化** → 对本仓的含义：SeaQL 2026-01-12 博客称 2.0 系列 API surface 已稳定，“other than dependency upgrades (`sqlx` 0.9), there won't be more major breaking changes”；同时外部技术分析指出 2.0 引入 dense entity 格式、three-query loader，且默认 feature 不再带 TLS（`sea-orm-cli` 仍带 native-tls 默认值需显式关闭）。本仓 `sea-orm = "1.0"`（锁 1.1.20），升级路径应是：先跑实体重新生成并 diff、再确认数据库连接在未启用 TLS 时的行为、最后与 B2 的 SQLx 0.9 同批验证——这正好对应本仓 `rustsec-exceptions.toml` 想清掉的 lockfile 例外 → 证据：[SeaORM 2.0 Migration Guide（SeaQL 官方博客）](https://www.sea-ql.org/blog/2026-01-12-sea-orm-2.0/)（2026-01-12，高）、[What's New in SeaORM 2.0（官方文档）](https://www.sea-ql.org/SeaORM/docs/introduction/whats-new/)（高）、[第三方技术分析（dense entity / TLS 默认值）](https://hysenlabs.com/projects/seaql-sea-orm)（中，待官方复核）。
- **B4 · MCP 2026-07-28 规范转为无状态核心，并弃用 Roots / Sampling / Logging** → 对本仓的含义：官方博客明确该版本移除 `initialize`/`initialized` 握手与会话（SEP-2575），协议版本等信息随每个请求的 `_meta` 传递；Streamable HTTP 行为改变、server-to-client 交互改为 MRTR 嵌在结果中，方法与工具名走 `Mcp-Method` / `Mcp-Name` HTTP 头便于网关路由与鉴权；Roots / Sampling / Logging 被 SEP-2577 弃用（至少 12 个月仍可用，但新实现不应采用），旧 HTTP+SSE 亦被视为弃用。本仓 `oa4rust/crates/mcp_server` 具体遵循哪个规范版本**未确证**，应作为一次独立审计：若仍是有状态 + 握手式实现，改成无状态可显著降低部署与横向扩展成本，但属于破坏性协议迁移，不能与“补几个 OA tool”混为一谈；原文 T01 只提到“扩展 tools/resources”，缺少这一层规范升级判断 → 证据：[The 2026-07-28 Specification（MCP 官方博客）](https://blog.modelcontextprotocol.io/posts/2026-07-28/)（2026-07-28，高）、[Streamable HTTP 规范](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http)（高）、[Key Changes / changelog](https://modelcontextprotocol.io/specification/2025-06-18/changelog)（高）、[SEP-2577 列表](https://modelcontextprotocol.io/seps)（高）。
- **B5 · MCP 已作为 AAIF 项目进入 Linux Foundation 治理，属于长期基础设施而非短期热点** → 对本仓的含义：官方两周年回顾与 Google 开源博客均显示 MCP 已进入 Agentic AI Foundation（AAIF）并由多家厂商 backing；这意味着 oa4rust 的 `mcp_server` 与 auto-checkin 的 MCP 工具化是值得持续投入的接口层，而不应改做私有插件协议。反证：网络上的“月下载量 9700 万 / 10000+ servers”等数字来自厂商或二手博客，本次未从官方核实，**不引用为事实**；治理归属本身也有二手来源（2025-12-09 说法），以官方博客为准 → 证据：[Two Years of MCP Builders（MCP 官方博客）](https://blog.modelcontextprotocol.io/posts/mcp-turns-two/)（2026-11-24，高）、[Google Open Source Blog · MCP and Agent Skills joining the AAIF](https://opensource.googleblog.com/2026/11/scaling-ai-agents-open-standards-mcp-aaif.html)（2026-11-11，高）、[AAIF 治理二手报道](https://byteiota.com/mcp-joins-linux-foundation-agentic-ai-gets-its-kubernetes-moment)（中，日期未复核）。
- **B6 · 同类数据增强项目近期仍高速迭代：NeMo Data Designer 已到 v0.10.0** → 对本仓的含义：NVIDIA-NeMo/DataDesigner 的 Releases 页显示 v0.10.0 于 2026-11-02 发布，README 强调“beyond simple LLM prompting”——统计分布、字段间相关性、生成结果校验。augmentor 已有多后端 LLM 增强、质量评分、去重、泄漏检测，差距不在“再多加一种增强算子”，而在**生成约束与校验的可配置化**、以及数据集卡/血缘；建议把 C03 的候选点优先级进一步收敛到后者 → 证据：[DataDesigner Releases（v0.10.0）](https://github.com/NVIDIA-NeMo/DataDesigner/releases)（2026-11-02，高）、[DataDesigner 仓库 README](https://github.com/NVIDIA-NeMo/DataDesigner)（高）、[nlpaug 仓库（版本 2.0.7，近期仍有提交）](https://github.com/makcedward/nlpaug)（高；具体提交日期未确证）。
- **B7 · LLM 教学项目的“新课”已转向线性注意力 / 稀疏注意力，原文 C04 的清单可扩充** → 对本仓的含义：rasbt/LLMs-from-scratch 主仓近期提交包含 LoRA 递归替换（2026-11-09，#1114）并新增 `ch04/08_deltanet`（DeltaNet 线性注意力）与 `ch04/09_dsa`（DeepSeek Sparse Attention，对应 DeepSeek-V3.2）附加章节。llm-lab 现有 BPE/RoPE/KV cache/LoRA/DPO 体系可顺着这条线补“注意力变体”章节，教学价值高于继续堆“更大模型”；注意该项目 star 数与 100k 公告来自仓库讨论区，非教育效果证据 → 证据：[LLMs-from-scratch commits（main）](https://github.com/rasbt/LLMs-from-scratch/commits/main/)（2026-11-09，高）、[ch04/08_deltanet](https://github.com/rasbt/LLMs-from-scratch/tree/main/ch04/08_deltanet)（高）、[ch04/09_dsa README](https://github.com/rasbt/LLMs-from-scratch/blob/main/ch04/09_dsa/README.md)（高，访问 2026-12-14）。
- **B8 · 开源塔防对照仍停留在浏览器 demo 层，laiyipao 的差异化方向得到反证支持** → 对本仓的含义：另有 `frandyjayr/Tower-Defense-Game` 用 HTML5/JS/MelonJS 实现四元素塔（earth/fire/water/wind），GitHub `tower-defense` topic 页显示 2026-11-18 仍有项目更新；但本次检索仍未找到“元素反应 + 服务端权威结算 + 运营后台”的成熟开源同类。结合 T07，laiyipao 应继续把投入放在服务端权威、回放校验与风控看板，而不是复刻前端塔防 demo；反证：商业塔防闭源，样本不足，不能据此断言市场空白 → 证据：[frandyjayr/Tower-Defense-Game](https://github.com/frandyjayr/Tower-Defense-Game)（高，访问 2026-12-14）、[GitHub tower-defense topic](https://github.com/topics/tower-defense)（2026-11-18 更新项，中）。

### C. 由本次补证触发的“过时方向”增量

- **按 2026-07-28 规范新写“有状态 + initialize 握手”的 MCP server 已是过时做法**：官方明确弃用握手/会话、旧 HTTP+SSE、Roots/Sampling/Logging，新实现不应采用；存量实现仍有至少 12 个月兼容窗口。→ 对本仓的含义：`mcp_server` 的新功能应直接按无状态规范设计，存量功能排期迁移。证据：[MCP 官方博客 2026-07-28](https://blog.modelcontextprotocol.io/posts/2026-07-28/)（2026-07-28，高）。
- **把“加更多增强算子”当作 augmentor 的进化主线**：外部同类已转向生成约束、相关性与结果校验（B6），单纯堆算子不再构成差异。证据：[DataDesigner Releases](https://github.com/NVIDIA-NeMo/DataDesigner/releases)（2026-11-02，高）。
