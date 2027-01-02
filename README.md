<div align="center">

<img src="docs/site/assets/banner.svg" alt="fakeToys" width="100%">

<br/>

### 一个装着若干「不那么玩具」的玩具箱

**从纯本机 Android 照片拼贴 PhotoMosaic 出发，到 Rust 企业级 OA 后端与三端前端、塔防元素反应 H5 游戏、AI 训练数据增强工具、大模型训练教学——**
**五个互相独立、各自能跑的实验性项目，共处一个 monorepo；PhotoMosaic 在总览中排在首位。**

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

[![Kotlin](https://img.shields.io/badge/Kotlin-2.5.0-7F52FF?logo=kotlin&logoColor=white)](https://kotlinlang.org/)
[![Android](https://img.shields.io/badge/Android-API%2028%2B-3DDC84?logo=android&logoColor=white)](https://developer.android.com/)
[![Rust](https://img.shields.io/badge/Rust-1.85%2B-f0874a?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Go](https://img.shields.io/badge/Go-1.26%2B-00ADD8?logo=go&logoColor=white)](https://go.dev/)
[![Vue](https://img.shields.io/badge/Vue-3.5-42b883?logo=vuedotjs&logoColor=white)](https://vuejs.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.9-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![Python](https://img.shields.io/badge/Python-3.12%2B-3776AB?logo=python&logoColor=white)](https://python.org/)
[![Node](https://img.shields.io/badge/Node-22%2B-339933?logo=node.js&logoColor=white)](https://nodejs.org/)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-14%2B-4169E1?logo=postgresql&logoColor=white)](https://www.postgresql.org/)
[![License](https://img.shields.io/badge/License-AGPL--3.0-blue?logo=gnu&logoColor=white)](LICENSE)

</div>

---

<a id="projects"></a>

## 📦 里面有什么

这是一个多语言、多技术栈的 monorepo。每个子项目自成一体，可单独构建、单独运行、单独测试。下表按总览顺序排列，**PhotoMosaic 第一**。

| 子项目 | 一句话 | 技术栈 | 规模（基线源码清点） |
| --- | --- | --- | --- |
| 🖼️ **[photomosaic](photomosaic/)** | 纯本机 Android 照片拼贴（主图拼贴 / 照片墙，不是打码），v0.0.1 | Kotlin · Jetpack Compose · Room · Gradle 9.9.4 | 84 个 `.kt`（67 主源码 + 17 JVM 单测文件） |
| 🦀 **[oa4rust](oa4rust/)** | Rust 企业级 OA 系统与三端前端 | Rust · Axum · Vue3 · uni-app · PostgreSQL | 76 crate（75 member + 根包）· 877 个 `.rs` |
| 💥 **[laiyipao](laiyipao/)** | 塔防 + 元素反应 H5 游戏 | Go · Fiber v3 · uni-app · Vue3 · PostgreSQL | 737 个 `.go` · 44 个 goose 迁移 · 62 处建表 |
| 🧪 **[augmentor](augmentor/)** | AI 训练数据增强工具 v3.0.0 | Python · FastAPI · React · Ant Design | 83 个 REST 端点 · 13 种导出格式 · 12 个页面组件 |
| 🧠 **[llm-lab](llm-lab/)** | 从零学大模型训练 | Python · NumPy · PyTorch | 12 篇讲义 · 172 个验证用例 |

> 清点口径：`git ls-files` 统计跟踪文件（`.kt` / `.rs` / `.go`）；crate 为 `oa4rust` 下 76 个 `Cargo.toml`（`crates/` 75 个成员 + 根包）；迁移/建表为 `laiyipao/server/migrations/*.sql` 的 44 个文件、62 条 `CREATE TABLE`；端点/导出格式/页面组件取自 `augmentor/api/main.py`、`augmentor/augmentor/export_enhanced.py` 的 `ExportFormat` 与 `augmentor/web/src/App.tsx`、页面目录（11 个功能页 + 404）；讲义为 `docs/projects/llm-lab/00`–`11`。

---

<a id="metrics"></a>

## 📊 质量仪表盘

<img src="docs/site/assets/dashboard.svg" alt="质量仪表盘" width="100%">

> 仪表盘与下表只写**可追溯的证据**：本轮实跑、仓内带日期的实测记录，或可用命令复核的源码清点；不再把历史值、不可复核的旧数字当作现状。Rust/Go/Python 覆盖率本轮没有重新跑全量，因此写最近可追溯的实测记录并注明口径、日期、来源，现行数字以对应 CI 产物或最新全量复跑为准。

<div align="center">

| 指标 | 数值（基线 `cfa7cd65a`，2027-01-03 校订） | 口径与证据 |
| :-- | :--: | :-- |
| 🖼️ photomosaic 工程基线 | **v0.0.1 · 84 个 `.kt`**（67 主源码 + 17 JVM 单测文件） | 版本取自 `photomosaic/app/build.gradle.kts` 的 `versionName = "0.0.1"` 与 `res/values/strings.xml` 的 `app_version`；文件数由 `git ls-files` 清点。Gradle/lint 单测本轮未复跑；CI 口径见 `.github/workflows/photomosaic-ci.yml`——`assembleDebug`、`testDebugUnitTest`、`lintDebug`、`assembleRelease`，并要求 JUnit 报告 `tests > 0` 且 failed / error / skipped 全为 0。设备/性能验收仍按 `photomosaic/README.md` 的 CI 说明保留为后续工作。 |
| 🦀 oa4rust · shared 家族行覆盖 | **93.07%**（2026-12-18 容器实测记录，10622 行） | `docs/work/oa4rust/notes/2026-12-18-001-rust-coverage-traceability.md`（t286）：`cargo llvm-cov -p shared -p shared_http -p shared_db -p shared_testkit --lib --summary-only`。现行数字由 `.github/workflows/oa4rust-ci.yml` 的 `shared-coverage` job 发布（artifact `shared-coverage` + job summary）；棘轮地板 92.5% 经 2026-12-19 t308 复核后不重钉。单 crate facade 口径已废弃，C7 拆分前的旧读数也不具可比性，均不再引用。本轮未复测。 |
| 💥 laiyipao · 语句覆盖 | **86.75%**（10581/12197，2026-12-18 全量重测记录） | `docs/work/laiyipao/notes/2026-12-18-002-coverage-current-reading.md`（t300）：在一次性 PG 16 容器重新迁移 + 种子后跑 `go test ./... -coverprofile=coverage-go.out -covermode=count`，再跑 `node scripts/coverage-gate.mjs coverage-go.out`；阈值已由 85% 提到 86%，同一 profile 改阈值后仍 PASS。本轮未复测。 |
| 🧪 augmentor · pytest 全量（含覆盖率门禁） | **11341 passed / 8 skipped**（2027-01-01 提交 `b1c3ff4f4` 的验证摘要，全绿） | `git show -s --format=%B b1c3ff4f4`：`验证：Python 全量 11341 passed/8 skipped、Web 759/759 tests+lint+build 全绿（t23）`。`augmentor/pytest.ini` 的 `addopts` 启用 `--cov=augmentor --cov=api --cov=cli --cov-branch --cov-fail-under=99`，全量通过即覆盖率门槛 99% 达标；该验证摘要未给出覆盖率小数，`coverage.xml` 不入库，这里不写具体百分比。本轮未复跑，以 `cd augmentor && python -m pytest` 最新全量为准。 |
| 🧠 llm-lab · 验证用例 | **172 / 172 通过**（本轮实跑，2027-01-03） | `cd llm-lab && python -m pytest tests/ -q`：172 个用例全部通过、EXIT 0；本机环境 Python 3.12.10、numpy 2.5.4、torch 2.14.1+cpu、pytest 9.1.1。numpy / pytest 本机版本略低于 `llm-lab/requirements.txt` 声明下限（numpy>=2.5.5、pytest>=9.2.0），该结果仅代表本轮环境。 |
| 🚦 编译告警门禁 | **19 项检查**（`--list` 实测） | `node scripts/check-warnings.mjs --list` 列出 19 个 id，清单见下文「19 项检查」。该脚本当前不包含 photomosaic：PhotoMosaic 由 `.github/workflows/photomosaic-ci.yml` 独立门禁。本轮只核对清单，未全跑脚本（需要各语言工具链）。 |
| 🤖 CI 流水线 | **15 条** | `git ls-files .github/workflows/*`；含 `photomosaic-ci.yml`、`docs.yml`、`warnings-gate.yml`、`supplychain-security.yml` 等。 |
| 全仓提交 | 基线 `cfa7cd65a` 时 **9,450** | `git rev-list --count HEAD`；`git rev-parse --is-shallow-repository` = false。随新提交增长，不写死为长期值。 |

</div>

---

<a id="architecture"></a>

## 🏗️ 架构总览

<img src="docs/site/assets/architecture.svg" alt="架构总览" width="100%">

```mermaid
graph LR
    PMCI["⚙️ photomosaic-ci<br/>Gradle 构建 · JVM 单测 · lint"] --> Mosaic["🖼️ photomosaic<br/>Kotlin · Compose · Room"]
    Gate["🚦 warnings-gate<br/>node scripts/check-warnings.mjs"] --> Rust["🦀 oa4rust<br/>Rust · Axum"]
    Gate --> Go["💥 laiyipao<br/>Go · Fiber v3"]
    Gate --> Py["🧪 augmentor<br/>Python · FastAPI"]
    Gate --> Lab["🧠 llm-lab<br/>Python · NumPy"]
    Rust --> DB1[("PostgreSQL")]
    Go --> DB2[("PostgreSQL")]
    Rust --> FE1["Vue3 Desktop<br/>uni-app Mobile"]
    Go --> FE2["uni-app H5<br/>Vue Admin"]
    Py --> FE3["React 12 Pages"]
    Mosaic --> DocSite["📚 docs/site<br/>Hugo + OINK 文档站"]
    Rust --> DocSite
    Go --> DocSite
    Py --> DocSite
    Lab --> DocSite

    style PMCI fill:#0c2638,stroke:#38bdf8,stroke-width:2px,color:#bae6fd
    style Mosaic fill:#1e293b,stroke:#38bdf8,color:#bae6fd
    style Gate fill:#1e1b4b,stroke:#818cf8,stroke-width:2px,color:#c7d2fe
    style Rust fill:#2a1a0e,stroke:#f0874a,color:#f6c453
    style Go fill:#07242a,stroke:#00b8d4,color:#5eead4
    style Py fill:#171442,stroke:#6d5efc,color:#a78bfa
    style Lab fill:#062a1e,stroke:#42b883,color:#6ee7b7
    style DocSite fill:#312e81,stroke:#a5b4fc,color:#e0e7ff
```

> 两条门禁并列：PhotoMosaic 走自己的 `photomosaic-ci.yml`（Android/Gradle），其余四个工程由 `warnings-gate` / `check-warnings.mjs` 统一核验；所有项目文档汇入 `docs/site`。

---

<a id="gates"></a>

## 🚦 编译告警零容忍

本仓库的门禁目标是**编译 / 构建告警零容忍**：出现告警就修掉，而不是把它压掉。跨项目统一入口是 `scripts/check-warnings.mjs`，当前 19 项检查；**PhotoMosaic 不在该脚本内**，它由独立的 `.github/workflows/photomosaic-ci.yml` 门禁（Gradle 构建 + JVM 单测报告门槛 + lint，具体判据见下表）。

判据是**编译器自己的输出**，而不是"命令退出码为 0"——很多工具链的告警不改变退出码（Vite / Rollup / lightningcss / Python 的 `SyntaxWarning` 都是这样），所以每项检查除了要求 exit 0，还要对输出做正则匹配，命中即失败。

> 依赖升级统一由 Dependabot PR 吸收；供应链审计、SBOM 与来源校验见 `.github/workflows/supplychain-security.yml` 及 `scripts/verify-provenance.sh`、`sbom.cdx.json`。

```bash
node scripts/check-warnings.mjs          # 全跑
node scripts/check-warnings.mjs --list   # 列出检查项
node scripts/check-warnings.mjs --only rust,admin
```

各子项目自身的门禁如下（PhotoMosaic 排在首位）：

| 子项目 | 门禁 |
|--------|------|
| 🖼️ photomosaic | `.github/workflows/photomosaic-ci.yml`：`./gradlew :app:assembleDebug :app:testDebugUnitTest :app:lintDebug :app:assembleRelease`，并校验 JUnit 报告 `tests > 0` 且 failures / errors / skipped 全为 0；`photomosaic/app/build.gradle.kts` 当前只设置 `jvmTarget = JVM_17`，未配置 `allWarningsAsErrors`，也不经过 `check-warnings.mjs` |
| oa4rust 后端（Rust） | `Cargo.toml` 的 `[workspace.lints.rust] warnings = "deny"`（75 个 workspace member 均 `[lints] workspace = true`；连同根包共 76 个 `Cargo.toml`），CI 另有 `cargo clippy -- -D warnings` |
| oa4rust desktop / mobile | CI 构建后由 `scripts/assert-no-warnings.sh` 断言日志无 `(!)` / `[lightningcss` / `warning:` |
| laiyipao server（Go） | `go vet` + `gofmt -l`（有输出即失败） |
| laiyipao admin / miniapp | 同上，构建日志断言 |
| augmentor / llm-lab（Python） | `python -W error::SyntaxWarning -m compileall` |
| augmentor/web | `eslint --max-warnings 0` + 构建日志断言 |

<details>
<summary><b>🔍 19 项检查清单（点击展开）</b></summary>

> 下表按 `scripts/check-warnings.mjs` 的 `CHECKS` 顺序逐项列出，编号与脚本一致（`node scripts/check-warnings.mjs --list` 实测 19 项）。

| # | id | 检查内容 |
|---|---|---|
| 1 | `rust-lints` | oa4rust/backend 全部成员继承 `deny(warnings)` |
| 2 | `admin-config-drift` | laiyipao admin 枚举映射与服务端白名单一致 |
| 3 | `script-paths` | 各项引用的本地脚本存在且已入库（防空转） |
| 4 | `rust` | oa4rust/backend（Rust，75 workspace member / 连同根包 76 个 `Cargo.toml`） |
| 5 | `desktop` | oa4rust desktop（Vue + Vite） |
| 6 | `mobile` | oa4rust mobile (uni-app H5) |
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

以下按总览顺序排列，**PhotoMosaic 第一**。

<details>
<summary><b>🖼️ photomosaic — 纯本机 Android 照片拼贴（v0.0.1）</b></summary>

纯本机 Android 照片拼贴应用（包名 `com.faketoys.photomosaic`，底部标识 `@annsshadow/faketoys · v0.0.1`）：从系统相册选取最多 **1000 张**照片，在设备本地拼成主图拼贴或照片墙，再由用户显式导出；是「用多张照片拼成一幅画」，不是打码。

**核心能力**
- 隐私边界：纯本机 Kotlin + Jetpack Compose + Room；Manifest 零 `uses-permission`、禁止明文流量、禁止云备份与设备间迁移；系统 Photo Picker 原件只读不写，私有工作副本只落在 `noBackupFilesDir`
- 主图拼贴：**3×3 空间感知 Lab 匹配 + 逐格仿射色彩迁移**，细节密度最高 **40×40** 网格；另有照片墙拼贴
- 高清导出：**2K–12K** 设备安全档位，JPG 质量 92/97/100 与 PNG 无损，由用户显式保存到相册或 SAF；内存不足自动降档

**当前规模与工具链（基线清点）**
- 84 个 `.kt` 文件（67 个主源码 + 17 个 JVM 单测文件），`versionName = 0.0.1`
- Gradle wrapper 9.9.4 / AGP 9.5.3 / Kotlin 2.5.0 / KSP 2.3.16 / Compose BOM 2026.12.00 / Room 2.8.5；compileSdk 37.2（API 37 + minor 2）、minSdk 28、targetSdk 37、build-tools 37.0.0、JDK 字节码目标 17

```bash
cd photomosaic
./gradlew :app:assembleDebug :app:testDebugUnitTest :app:lintDebug
```

> 本轮未复跑 Gradle 单测；CI 门禁与报告判据见 `.github/workflows/photomosaic-ci.yml`。详见 [photomosaic/README.md](photomosaic/README.md) 和 [docs/projects/photomosaic/README.md](docs/projects/photomosaic/README.md)

</details>

<details>
<summary><b>🦀 oa4rust — Rust 企业级 OA 系统</b></summary>

oa4rust 是一套面向企业的 OA 系统实现，追求更强的性能、内存安全与更低的资源占用。

**架构特点**
- 后端：Axum + Tokio 异步栈，PostgreSQL 持久化，**76 个 crate** 的 Cargo workspace（75 member + 根包，877 个 `.rs` 跟踪文件）
- 前端：pnpm workspace 统一管理桌面端（Vue3 + Vite）和移动端（uni-app H5；当前仅 H5 目标，`pnpm --filter @oa4rust/mobile build:h5`）
- 类型驱动 SDK：统一 API 客户端服务两端，跨账号缓存隔离保护
- 质量保障：TypeScript strict 模式（`tsconfig.base.json`）、Vitest 单测、Playwright E2E（含 mocked 配置）、三端契约守卫（`tests/contracts/`）

**工程成果**
- 前端工程：`pnpm test` / `test:a11y` / `test:coverage` / `test:mobile` / `typecheck` / `build` 等脚本齐全，CI 见 `.github/workflows/oa4rust-web.yml`
- 覆盖率：shared 家族四 crate 行覆盖 **93.07%**（2026-12-18 容器实测记录，10622 行）；现行数字与棘轮口径见上表及 `oa4rust-ci` 的 `shared-coverage` job 产物
- 契约守卫：三端 API 契约测试 + OpenAPI 生成物与路由源码一致（regen diff 为空）
- 安全门禁：HttpOnly Cookie + CSRF/CORS、RustSec 依赖审计、浏览器会话与代理部署说明见 `oa4rust/backend/docs/security/`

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
- 元素反应矩阵：5 元素 × 7 反应链，反应伤害中攻击力权重结构性 ≤30%，堆数值无法绕过搭配收益
- 确定性战斗：定点整数 + 确定性 PRNG，回放哈希验真，任何人可取回种子重放证伪可疑分数
- 地形机制：5 类可交互地形（油桶 / 潮汐闸 / 旋转风障 / 崩塌掩体 / 蓄能塔），25% 的关卡使用
- 防线值守：构筑快照固化为他人可本地模拟的挑战，服务端不跑战斗引擎

**工程完善**
- 三端 CI 进仓：`.github/workflows/laiyipao-ci.yml` 覆盖 Go server（build / vet / test + 覆盖率门禁）、Vue admin、uni-app H5 miniapp（type-check / lint / Vitest / 构建）
- 44 个 goose 迁移、62 处 `CREATE TABLE` 建表语句；内容规模 42 技能 / 100 关 / 21 敌人 / 96 专精节点 / 5 类地形（`laiyipao/README.md` 概要）
- 双端契约守卫、公式一致性测试可执行检查，100 关零死锁验证（`docs/projects/laiyipao/02-实现内容与验证.md`）
- 覆盖率记录：全包合并 profile 语句覆盖 **86.75%**（10581/12197，2026-12-18 全量重测；见上表，本轮未复测）

```bash
cd laiyipao/server
export DATABASE_URL="postgres://postgres@127.0.0.1:5432/laiyipao?sslmode=disable"
go run ./cmd/migrate && go run ./cmd/seed && go run ./cmd/api
```

> 详见 [laiyipao/README.md](laiyipao/README.md)

</details>

<details>
<summary><b>🧪 augmentor — AI 训练数据增强工具 v3.0.0</b></summary>

将少量种子数据扩充为高质量多轮问答对，当前版本 **3.0.0**（`augmentor/augmentor/__init__.py`）。

**核心能力**
- 多模型支持：百度 ERNIE、OpenAI、Ollama、Claude、Gemini（`augmentor/augmentor/models/`）
- 质量控制：语义相似度、回答相关性、多样性多维评分 + 向量去重
- 数据安全：隐私脱敏（含增强模式）、训练/测试泄漏检测、就绪审计
- 多格式导出：13 种（`ExportFormat` 枚举，含 JSON / JSONL / CSV / TSV、Alpaca、ShareGPT、ChatML、Llama-Factory、Vicuna、Belle、OpenAI、HuggingFace、RAW）

**当前状态（v3.0.0）**
- 接口：**83 个 REST 端点**全部声明 `response_model`，OpenAPI 契约与前端消费面双向守门（`augmentor/README.md`）
- Web：React 19 + Ant Design 6 + Vite；12 个页面组件（11 个功能页 + 404），预算 / 类型 / lint / Vitest 门禁在 `ai-platform-ci.yml`
- 工程化：断点续传、流式处理、异步引擎；`pytest.ini` 钉覆盖率门槛 99%
- 质量读数：见上表——最近可追溯的全量验证摘要是 2027-01-01 提交 `b1c3ff4f4`：Python 全量 11341 passed / 8 skipped，Web 759/759 tests+lint+build 全绿；pytest 覆盖率门槛 99% 随全量通过达标。本轮未复跑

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
- **12 篇中文讲义**（00–11）：学习路线、分词、注意力、Transformer、训练、微调、对齐、评估、推理优化、现代 LLM 组件
- **172 个验证用例**：本轮（2027-01-03）在 Python 3.12.10 + torch 2.14.1+cpu 实跑 `pytest tests/ -q`，172/172 通过（环境细节见上表）；覆盖数值梯度校验、KV cache 等价性、端到端冒烟测试、讲义代码同步守卫等
- 可视化：注意力热力图、尺度实验（参数量 vs loss）

```bash
cd llm-lab
pip install -r requirements.txt
python -m minigrad.train  # loss ~4.1 → ~0.25（README 记录末步 train 约 0.252）
pytest tests/ -q          # 172 passed（2027-01-03 本轮复跑）
```

> 详见 [llm-lab/README.md](llm-lab/README.md) · 讲义从 [`docs/projects/llm-lab/00-学习路线.md`](docs/projects/llm-lab/00-学习路线.md) 开始

</details>

---

## 🗂️ 仓库结构

```
fakeToys/
├── photomosaic/      # 🖼️ 首位项目：Android 本地照片拼贴（Kotlin + Compose + Room，v0.0.1）
│   ├── app/          # 📱 主模块（contract / data / render / media / export / ui）
│   └── gradle/       # 🧩 Gradle 9.9.4 wrapper 与版本目录
├── oa4rust/          # 🦀 Rust OA 后端 + 前端双端（76 crates / 877 个 .rs + Vue3 + uni-app）
├── laiyipao/         # 💥 塔防元素反应游戏（Go · Fiber v3 + uni-app H5 + Vue admin）
├── augmentor/        # 🧪 AI 数据增强工具（Python + FastAPI + React）
├── llm-lab/          # 🧠 大模型训练教学（Python + NumPy/PyTorch）
├── docs/             # 📚 文档站源 + 方案/评审/审计文档
│   ├── projects/     # 📖 五个子项目的已发布文档源（Hugo 挂载点）
│   │   └── photomosaic/  # 🖼️ 照片拼贴文档源（排在首位）
│   ├── site/         # ⚙️ Hugo + OINK 站点构建输入（含三张总览 SVG）
│   ├── shared/       # 📚 跨项目解决方案与报告
│   └── work/         # 🗂️ 过程产物（计划/审计/ops）
├── scripts/          # 🛠️ 通用脚本（check-warnings.mjs 等）
└── .github/workflows # 🤖 15 条 CI 流水线
```

<a id="quickstart"></a>

## 🚀 快速开始

各子项目独立运行，请进入对应目录按其 README 操作（下表与命令均以 **PhotoMosaic 第一** 排列）：

| 子项目 | 环境要求 |
|--------|---------|
| 🖼️ **photomosaic** | JDK 17+（字节码目标 17）、Android SDK platform `android-37.2`、build-tools 37.0.0；Gradle wrapper 9.9.4 随仓库提供 |
| 🦀 **oa4rust** | Rust 1.85+（CI 用 1.100.1；仓库 `rust-toolchain.toml` 同钉）、PostgreSQL 14+、Node 22 + pnpm 11.25.0 |
| 💥 **laiyipao** | Go 1.26.12（`go.mod`）、PostgreSQL 15+、Node 22 + pnpm 11.25.0（构建 admin / miniapp） |
| 🧪 **augmentor** | Python 3.12+（`requirements-core.txt` 的 numpy>=2.5.5 等要求；Web UI 构建另需 Node.js 22.12+） |
| 🧠 **llm-lab** | Python 3.12+（numpy>=2.5.5；torch 可选，>=2.16.0 见 `requirements-torch.txt`） |

```bash
# 首位项目 PhotoMosaic：构建 Debug APK + JVM 单测 + lint
cd photomosaic && ./gradlew :app:assembleDebug :app:testDebugUnitTest :app:lintDebug
```

## 📖 文档站

`docs/projects/` 下的 **photomosaic / oa4rust / laiyipao / augmentor / llm-lab** 五个目录会发布成可浏览的书页式站点（Hugo + OINK，带全文检索），**PhotoMosaic 专栏排在首位**：

**在线地址**：<https://annsshadow.github.io/fakeToys/>

文档总索引见 [`docs/README.md`](docs/README.md)；站点构建输入在 `docs/site/`，布局约定见 [`docs/STRUCTURE.md`](docs/STRUCTURE.md)；`docs/shared/` 与 `docs/work/` 下的方案/审计/计划等不入站。

```bash
# 本地预览（需 Hugo Extended >= 0.172.0 与 Go >= 1.27.4）
cd docs/site && hugo server --noBuildLock

# 发布：push main 即由 .github/workflows/docs.yml 构建并部署到 GitHub Pages
```

发布前 CI 会校验五个项目栏目页、侧边栏标签与标题渲染均存在（`.github/workflows/docs.yml`）；文档站首页、导航与索引随五个项目的最新文档同步更新。

## 📄 开源协议

本仓库以 **[GNU AGPL-3.0](LICENSE)** 授权。


---

<div align="center">

**fakeToys** —— 名字叫「玩具」，里面的东西大多认真在做。

<sub>自绘 SVG · 无第三方服务 · 数据来自仓内实测记录与源码清点 · 基线 cfa7cd65a / 2027-01-03 校订</sub>

</div>
