<div align="center">

<img src="docs/site/assets/banner.svg" alt="fakeToys" width="100%">

<br/>

### 一个装着若干「不那么玩具」的玩具箱

**从 Rust 企业级 OA 后端与三端前端，到塔防元素反应 H5 游戏、AI 训练数据增强工具、大模型训练教学，再到纯本机 Android 照片拼贴——**
**五个互相独立、各自能跑的实验性项目，共处一个 monorepo。**

<br/>

<a href="#projects"><kbd>📦</kbd> 项目</a>
&nbsp;·&nbsp;
<a href="#metrics"><kbd>📊</kbd> 指标</a>
&nbsp;·&nbsp;
<a href="#architecture"><kbd>🏗️</kbd> 架构</a>
&nbsp;·&nbsp;
<a href="#gates"><kbd>🚦</kbd> 门禁</a>
&nbsp;·&nbsp;
<a href="#quickstart"><kbd>🚀</kbd> 上手</a>

<br/>

[![Rust](https://img.shields.io/badge/Rust-1.85%2B-f0874a?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Go](https://img.shields.io/badge/Go-1.26%2B-00ADD8?logo=go&logoColor=white)](https://go.dev/)
[![Vue](https://img.shields.io/badge/Vue-3.5-42b883?logo=vuedotjs&logoColor=white)](https://vuejs.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.8-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![Python](https://img.shields.io/badge/Python-3.10%2B-3776AB?logo=python&logoColor=white)](https://python.org/)
[![Node](https://img.shields.io/badge/Node-22%2B-339933?logo=node.js&logoColor=white)](https://nodejs.org/)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-14%2B-4169E1?logo=postgresql&logoColor=white)](https://www.postgresql.org/)
[![License](https://img.shields.io/badge/License-AGPL--3.0-blue?logo=gnu&logoColor=white)](LICENSE)

</div>

---

<a id="projects"></a>

## 📦 里面有什么

这是一个多语言、多技术栈的 monorepo。每个子项目自成一体，可单独构建、单独运行、单独测试。

| 子项目 | 一句话 | 技术栈 | 规模 |
| --- | --- | --- | --- |
| 🦀 **[oa4rust](oa4rust/)** | Rust 企业级 OA 系统与三端前端 | Rust · Axum · Vue3 · uni-app · PostgreSQL | 76 crate（75 member + 根包） |
| 💥 **[laiyipao](laiyipao/)** | 塔防 + 元素反应 H5 游戏 | Go · Fiber · uni-app · Vue3 · PostgreSQL | 710 `.go` · 61 表 · 42 迁移 |
| 🧪 **[augmentor](augmentor/)** | AI 训练数据增强工具 v3.0 | Python · FastAPI · React · Ant Design | 83 端点 · 单测 1.1 万+ |
| 🧠 **[llm-lab](llm-lab/)** | 从零学大模型训练 | Python · NumPy · PyTorch | 12 讲义 · 172 用例 |
| 🖼️ **[photomosaic](photomosaic/)** | Android 本地照片拼贴（主图拼贴 / 照片墙，非打码），v0.0.1 | Kotlin · Compose · Room · Gradle 9.9.4 | 文档入口：[docs/projects/photomosaic/README.md](docs/projects/photomosaic/README.md) |

---

<a id="metrics"></a>

## 📊 质量仪表盘

<img src="docs/site/assets/dashboard.svg" alt="质量仪表盘" width="100%">

> 以上均为**实测值**，非宣称值。口径逐项标注：oa4rust 为 shared crate 行覆盖率（`cargo llvm-cov`，现行数字以 oa4rust-ci 的 shared-coverage job 产物为准），augmentor 为核心包行覆盖率（`coverage.xml`），laiyipao 为全包合并 profile 语句覆盖率（`go tool cover -func`）。

<div align="center">

| 指标 | 数值 | 证据来源 |
| :-- | :--: | :-- |
| Rust · oa4rust 行覆盖 | **95.01%**（历史值） | `docs/work/cross/plans/2026-11-08-003-remaining-work-plan.md`（2026-10-30 容器内实测，C7 拆分前）。现行数字由 oa4rust-ci 的 shared-coverage job 产出（artifact `shared-coverage` + job summary）；2026-12-18 复核实测 91.86%（`-p shared --lib`，已废弃的单 crate 口径）/ 93.07%（shared 家族四 crate），旧值不可直接比较。棘轮地板 92.5（家族口径）已在 2026-12-19 复核后确认不重钉，见 `docs/work/oa4rust/notes/2026-12-18-001-rust-coverage-traceability.md` |
| Python · augmentor 行覆盖 | **99.51%** | `augmentor/coverage.xml`（全量复跑，2026-11-15：TOTAL 16074/78/4480/52，门槛 99%） |
| Go · laiyipao 语句覆盖 | **86.75%** | `docs/work/laiyipao/notes/2026-12-18-002-coverage-current-reading.md`（2026-12-18 全量 profile 实测 10581/12197，阈值 86%） |
| augmentor 单测 | **以最新全量复跑为准（1.1 万+）** | `cd augmentor && python -m pytest`；精确通过数随每次提交变化，不在此写死（历次全量读数见 augmentor 台账） |
| 编译告警门禁 | **19 项检查**（`node scripts/check-warnings.mjs --list` 实测） | `node scripts/check-warnings.mjs`；清单见下文「19 项检查」 |
| 全仓提交 | **以 `git rev-list --count HEAD` 为准** | 浅克隆下读数会偏小，不写死数字 |

</div>

---

<a id="architecture"></a>

## 🏗️ 架构总览

<img src="docs/site/assets/architecture.svg" alt="架构总览" width="100%">

```mermaid
graph LR
    Gate["🚦 warnings-gate<br/>node scripts/check-warnings.mjs"] --> Rust["🦀 oa4rust<br/>Rust · Axum"]
    Gate --> Go["💥 laiyipao<br/>Go · Fiber"]
    Gate --> Py["🧪 augmentor<br/>Python · FastAPI"]
    Gate --> Lab["🧠 llm-lab<br/>Python · NumPy"]
    Mosaic["🖼️ photomosaic<br/>Kotlin · Compose · Room"]
    DocSite["📚 docs/site<br/>Hugo + OINK 文档站"]

    Rust --> DB1[("PostgreSQL")]
    Go --> DB2[("PostgreSQL")]
    Rust --> FE1["Vue3 Desktop<br/>uni-app Mobile"]
    Go --> FE2["uni-app H5<br/>Vue Admin"]
    Py --> FE3["React 11 Pages"]
    Rust --> DocSite
    Go --> DocSite
    Py --> DocSite
    Lab --> DocSite
    Mosaic --> DocSite

    style Gate fill:#1e1b4b,stroke:#818cf8,stroke-width:2px,color:#c7d2fe
    style Rust fill:#2a1a0e,stroke:#f0874a,color:#f6c453
    style Go fill:#07242a,stroke:#00b8d4,color:#5eead4
    style Py fill:#171442,stroke:#6d5efc,color:#a78bfa
    style Lab fill:#062a1e,stroke:#42b883,color:#6ee7b7
    style Mosaic fill:#1e293b,stroke:#38bdf8,color:#bae6fd
    style DocSite fill:#312e81,stroke:#a5b4fc,color:#e0e7ff
```

---

<a id="gates"></a>

## 🚦 编译告警零容忍

本仓库的门禁是**所有子项目编译 0 告警**。不是"尽量少"，是 0：出现一条告警即视为构建失败。

判据是**编译器自己的输出**，而不是"命令退出码为 0"——很多工具链的告警不改变退出码（Vite / Rollup / lightningcss / Python 的 `SyntaxWarning` 都是这样），所以每项检查除了要求 exit 0，还要对输出做正则匹配，命中即失败。

> 依赖升级统一由 Dependabot PR [#418](https://github.com/annsshadow/fakeToys/pull/418) 吸收；供应链审计、SBOM 与来源校验见 `.github/workflows/supplychain-security.yml` 及 `scripts/verify-provenance.sh`、`sbom.cdx.json`。

```bash
node scripts/check-warnings.mjs          # 全跑
node scripts/check-warnings.mjs --list   # 列出检查项
node scripts/check-warnings.mjs --only rust,admin
```

各子项目自身也把"告警=错误"写进了配置，所以直接跑各自的构建命令同样会失败：

| 子项目 | 门禁 |
|--------|------|
| oa4rust 后端（Rust） | `Cargo.toml` 的 `[workspace.lints.rust] warnings = "deny"`（75 个 workspace member 均 `[lints] workspace = true`；连同根包共 76 个 `Cargo.toml`），CI 另有 `cargo clippy -- -D warnings` |
| oa4rust desktop / mobile | CI 构建后由 `scripts/assert-no-warnings.sh` 断言日志无 `(!)` / `[lightningcss` / `warning:` |
| laiyipao server（Go） | `go vet` + `gofmt -l`（有输出即失败） |
| laiyipao admin / miniapp | 同上，构建日志断言 |
| augmentor / llm-lab（Python） | `python -W error::SyntaxWarning -m compileall` |
| augmentor/web | `eslint --max-warnings 0` + 构建日志断言 |

<details>
<summary><b>🔍 19 项检查清单（点击展开）</b></summary>

> 下表按 `scripts/check-warnings.mjs` 的 `CHECKS` 顺序逐项列出，编号与脚本一致。

| # | id | 检查内容 |
|---|---|---|
| 1 | `rust-lints` | oa4rust/backend 全部成员继承 `deny(warnings)` |
| 2 | `admin-config-drift` | laiyipao admin 枚举映射与服务端白名单一致 |
| 3 | `script-paths` | 各项引用的本地脚本存在且已入库（防空转） |
| 4 | `rust` | oa4rust/backend（Rust，75 workspace member / 连同根包 76 个 `Cargo.toml`） |
| 5 | `desktop` | oa4rust desktop（Vue + Vite） |
| 6 | `mobile` | oa4rust mobile（uni-app H5 + 微信小程序） |
| 7 | `go` | laiyipao/server（Go） |
| 8 | `admin` | laiyipao/admin（Vue + Vite） |
| 9 | `miniapp` | laiyipao/miniapp（uni-app H5 源码） |
| 10 | `augmentor-web` | augmentor/web（React + Vite） |
| 11 | `augmentor` | augmentor（Python 字节码编译） |
| 12 | `llm-lab` | llm-lab（Python 字节码编译） |
| 13 | `llm-lab-tests` | llm-lab（pytest 行为面，已由 `llm-lab-ci.yml` 的 numpy-gate 等价覆盖） |
| 14 | `r7-readonly-cross-check` | oa4rust R7 只读挂写交叉验证（0 疑似含写） |
| 15 | `license` | 全仓源码 SPDX 标识符 |
| 16 | `openapi-paths` | oa4rust OpenAPI 生成物与路由源码不脱节（regen diff 为空） |
| 17 | `generated-tests` | oa4rust `tests_generated.rs` 与生成器逐字一致（O14 门禁） |
| 18 | `generated-artifacts` | oa4rust 其余 Python 生成器产物与源码一致（MCP 路由表） |
| 19 | `docs-integrity` | docs/shared/solutions 的 module 路径与互链真实存在 |

</details>

> ⚠️ 不要用 `VITE_CONFIG_NATIVE_IGNORE_WARNING` 这类开关压掉告警——那是把门禁关掉，不是修问题。

---

## 📚 各子项目速览

<details>
<summary><b>🦀 oa4rust — Rust 企业级 OA 系统</b></summary>

oa4rust 是一套面向企业的 OA 系统实现，追求更强的性能、内存安全与更低的资源占用。

**架构特点**
- 后端：Axum + Tokio 异步栈，PostgreSQL 持久化，**76 个 crate** 的 Cargo workspace
- 前端：pnpm workspace 统一管理桌面端（Vue3 + Vite）和移动端（uni-app）
- 类型驱动 SDK：统一 API 客户端服务两端，跨账号缓存隔离保护
- 质量保障：TypeScript strict 模式、Vitest 单测、Playwright E2E、三端契约守卫

**工程成果**
- 前端 main bundle 优化：1124KB → 96KB（-91%）；当前实测 main chunk 41KB，vendor 独立分包
- 覆盖率突破：shared crate 行覆盖 **95.01%**（历史值，C7 拆分前口径；现行数字见上表与 oa4rust-ci 的 shared-coverage job 产物）
- 契约守卫：三端 API 契约测试 + OpenAPI 生成物与路由源码一致（regen diff 为空）
- 安全门禁：HttpOnly Cookie + CSRF/CORS、RustSec 供应链审计、口令不入 URL

```bash
# 后端
cd oa4rust/backend
cp .env.example .env && cargo run

# 前端
cd oa4rust
pnpm install && pnpm dev
```

> 详见 [oa4rust/README.md](oa4rust/README.md) 和 [oa4rust/backend/README.md](oa4rust/backend/README.md)

</details>

<details>
<summary><b>💥 laiyipao — 塔防 + 元素反应 H5 游戏</b></summary>

仿《向僵尸开炮》玩法的塔防 + 元素反应游戏，美术 100% Canvas 程序化绘制。

**核心创新**
- 元素反应矩阵：攻击力权重结构性 ≤30%，堆数值无法绕过搭配收益
- 确定性战斗：定点整数 + 确定性 PRNG，回放哈希验真
- 地形机制：5 类可交互地形（油桶/潮汐闸/风障/掩体/蓄能塔），25% 关卡使用
- 防线值守：构筑快照本地模拟，服务端不跑战斗引擎

**工程完善**
- CI 全面进仓：Go server / Vue admin / uni-app H5 三端自动化测试
- 61 张业务表 + 42 个 goose 迁移、端到端验收脚本
- 双端契约守卫、公式一致性测试、100 关零死锁验证

```bash
cd laiyipao/server
export DATABASE_URL="postgres://postgres@127.0.0.1:5432/laiyipao?sslmode=disable"
go run ./cmd/migrate && go run ./cmd/seed && go run ./cmd/api
```

> 详见 [laiyipao/README.md](laiyipao/README.md)

</details>

<details>
<summary><b>🧪 augmentor — AI 训练数据增强工具 v3.0</b></summary>

将少量种子数据扩充为高质量多轮问答对。**v3.0** 已发布。

**核心能力**
- 多模型支持：百度 ERNIE、OpenAI、Ollama、Claude、Gemini
- 质量控制：语义相似度、回答相关性、多样性多维评分 + 向量去重
- 数据安全：隐私脱敏、训练/测试泄漏检测、就绪审计
- 多格式导出：JSONL、Llama-Factory、Alpaca、ShareGPT、ChatML、CSV

**v3.0 升级**
- 性能：流式处理峰值 22.70MB→1.66MB、dedup 内存 9536MB→20MB
- 健壮性：**单测 1.1 万+**（以 `cd augmentor && python -m pytest` 最新全量复跑为准；`coverage.xml` 行覆盖 **99.51%** 为 2026-11-15 历史值），错误分类、自动重试、配置写入闭环
- API：**83 个 REST 端点**全部声明 `response_model`
- Web：React 11 个功能页 + Ant Design

```bash
cd augmentor
pip install -r requirements.txt
uvicorn api.main:app --port 8000
```

> 详见 [augmentor/README.md](augmentor/README.md)

</details>

<details>
<summary><b>🧠 llm-lab — 从零学大模型训练</b></summary>

可运行、可验证、带完整中文讲义。目标不是堆术语，而是让你亲手把一个 GPT **从零造出来 → 训练起来 → 再优化**。

**两条代码轨**
- **minigrad**：纯 NumPy 手写 autograd + GPT，任何环境可跑
- **torchgpt**：PyTorch 复刻 nanoGPT，演示 AMP/梯度累积/LoRA/DPO

**学习资源**
- 12 篇中文讲义（00–11）：分词、注意力、Transformer、训练、微调、对齐、评估、推理优化
- 172 个验证用例（Python 3.12.10 + torch 2.14.1+cpu 实测全绿）：数值梯度校验、KV cache 等价性、端到端冒烟测试
- 可视化：注意力热力图、尺度实验（参数量 vs loss）

```bash
cd llm-lab
pip install -r requirements.txt
python -m minigrad.train  # loss ~4.1 → ~0.25（末步 train 实测约 0.252）
pytest tests/ -q          # 172 passed
```

> 详见 [llm-lab/README.md](llm-lab/README.md) · 讲义从 [`docs/projects/llm-lab/00-学习路线.md`](docs/projects/llm-lab/00-学习路线.md) 开始

</details>

<details>
<summary><b>🖼️ photomosaic — Android 本地照片拼贴（v0.0.1）</b></summary>

纯本机 Android 照片拼贴应用（包名 `com.faketoys.photomosaic`，底部标识 `@annsshadow/faketoys · v0.0.1`）：从系统相册选取最多 **1000 张**照片，在设备本地拼成主图拼贴或照片墙；是「用多张照片拼成一幅画」，不是 pixelation 打码。

**核心能力**
- 隐私边界：纯本机 Kotlin + Compose + Room，Manifest 零权限、无备份、禁止明文流量；原件只读不写
- 主图拼贴：**3×3 空间感知 Lab 匹配 + 逐格仿射色彩迁移**，最高 **40×40** 网格；另有照片墙拼贴
- 高清导出：2K–12K 设备安全档位，JPG 质量 92/97/100 与 PNG 无损，由用户显式保存

**工具链**
- Gradle 9.9.4 / AGP 9.5.3 / Kotlin 2.5.0 / Compose BOM 2026.12.00 / compileSdk 37.2 / minSdk 28

> 详见 [photomosaic/README.md](photomosaic/README.md) 和 [docs/projects/photomosaic/README.md](docs/projects/photomosaic/README.md)

</details>

---

## 🗂️ 仓库结构

```
fakeToys/
├── oa4rust/          # 🦀 Rust OA 后端 + 前端双端（76 crates + Vue3 + uni-app）
├── laiyipao/         # 💥 塔防元素反应游戏（Go server + uni-app + Vue admin）
├── augmentor/        # 🧪 AI 数据增强工具（Python + FastAPI + React）
├── llm-lab/          # 🧠 大模型训练教学（Python + NumPy/PyTorch）
├── photomosaic/      # 🖼️ Android 本地照片拼贴（Kotlin + Compose + Room）
│   ├── app/          # 📱 主模块（contract / data / render / export / ui）
│   └── gradle/       # 🧩 Gradle 9.9.4 wrapper 与依赖目录
├── docs/             # 📚 文档站源 + 方案/评审/审计文档
│   ├── projects/     # 📖 五个子项目的已发布文档源（Hugo 挂载点）
│   │   └── photomosaic/  # 🖼️ 照片拼贴文档源
│   ├── site/         # ⚙️ Hugo + OINK 站点构建输入
│   ├── shared/       # 📚 跨项目解决方案与报告
│   └── work/         # 🗂️ 过程产物（计划/审计/ops）
├── scripts/          # 🛠️ 通用脚本（check-warnings.mjs 等）
└── .github/workflows # 🤖 15 条 CI 流水线
```

<a id="quickstart"></a>

## 🚀 快速开始

各子项目独立运行，请进入对应目录按其 README 操作：

| 子项目 | 环境要求 |
|--------|---------|
| **oa4rust** | Rust 1.85+（CI 用 1.100.1）、PostgreSQL 14+、Node 22 + pnpm 11 |
| **laiyipao** | Go 1.26+、PostgreSQL 15+、Node + pnpm |
| **augmentor** | Python 3.12+（核心依赖 numpy 2.5.5 要求 3.12+；产品码语法下限 3.10） |
| **llm-lab** | Python 3.12+（torch 可选） |
| **photomosaic** | JDK 17+、Android SDK 37.2、build-tools 37.0.0 |

```bash
cd photomosaic && ./gradlew :app:assembleDebug :app:testDebugUnitTest :app:lintDebug
```

## 📖 文档站

`docs/projects/` 下的 **laiyipao / llm-lab / oa4rust / augmentor / photomosaic** 五个目录会发布成可浏览的书页式站点（Hugo + OINK，带全文检索）：

**在线地址**：<https://annsshadow.github.io/fakeToys/>

文档总索引见 [`docs/README.md`](docs/README.md)；站点构建输入在 `docs/site/`，布局约定见 [`docs/STRUCTURE.md`](docs/STRUCTURE.md)；`docs/shared/` 与 `docs/work/` 下的方案/审计/计划等不入站。

```bash
# 本地预览（需 Hugo Extended >= 0.172 与 Go >= 1.27）
cd docs/site && hugo server --noBuildLock

# 发布：push main 即由 .github/workflows/docs.yml 构建并部署到 GitHub Pages
```

发布前 CI 会校验五个项目栏目页均存在。

## 📄 开源协议

本仓库以 **[GNU AGPL-3.0](LICENSE)** 授权。


---

<div align="center">

**fakeToys** —— 名字叫「玩具」，里面的东西大多认真在做。

<sub>自绘 SVG · 无第三方服务 · 数据均来自仓库实测</sub>

</div>
