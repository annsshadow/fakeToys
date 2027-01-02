# 照片马赛克画布（fakeToys 纯本地 Android 应用）— 调研与设计文档索引

- 主题：为 fakeToys 新增纯本地 Android 照片拼贴/马赛克应用；硬约束 **最多 1000 张照片、不联网、不云备份、本地导出**。
- 状态：**t4 综合与契约冻结 v1.0（2027-01-02）**。本目录只含调研与设计文档，**尚无应用代码**；实现由 t5（骨架/构建/契约落地）→ t6/t7/t8 并行（数据导入 / 引擎渲染导出 / UI）→ t9（验证）推进，见 `.agent-teams` 任务板（队长维护，成员不直接编辑）。
- 作者：solution-architect（t4）。独立评审须由非作者完成；t4 不评审自己的实现。

## 1. 阅读顺序

| 顺序 | 文档 | 内容 | 读者 |
|---|---|---|---|
| 1 | [综合调研报告与需求裁决](2027-01-02-synthesis-research-report.md) | 三路调研综合、版本核验矩阵、冲突裁决 D1–D12、风险登记册、公共来源 | 全员/队长/评审 |
| 2 | [需求基线](requirements.md) | 产品范围、冻结计数口径、FR/NFR、失败与恢复语义、降级契约、非目标 | 全员 |
| 3 | [架构决策记录 ADR-001…012](adr/2027-01-02-architecture-decisions.md) | 每个关键决策的背景/决策/备选/依据/后果/风险 | 全员/评审 |
| 4 | [验收标准](acceptance-criteria.md) | H/F/P/D 量化条目、方式标签 `[JVM]/[STATIC]/[BUILD]/[DEVICE]`、追溯矩阵、判定规则 | t9/评审/队长 |
| 5 | [冻结工程契约](engineering-contract.md) | 目录与所有权、版本目录、Manifest/XML、Kotlin 公共 API 与数据模型、算法公式、存储/导入/生成/导出行为、验证命令、t5 DoD、变更控制 | t5/t6/t7/t8/t9 |

**原始调研（三路独立产出，保持原文不改；t4 只综合裁决）**

| 调研 | 文档 | 要点 |
|---|---|---|
| t1 技术/平台 | [Android 媒体导入与渲染技术调研](android-media-import-render-research.md) | Photo Picker 动态上限、ImageDecoder、三级内存管线、4096 导出与降档、WorkManager/Android 17 内存限制调研、A1–A16 验收草案 |
| t2 隐私/合规 | [隐私、本地存储与发布合规调研](research/2027-01-02-privacy-local-storage.md) | C1–C7 硬约束、私有工作副本导入模型、三段备份排除 XML、零权限导出、依赖白名单、Play 合规、门禁清单 |
| t3 产品/交互 | [产品交互与竞品调研](research/2027-01-02-product-interaction-research.md) | 主图马赛克 + 照片墙、P0/P1/非目标、状态机、降级契约、边界、D1–D10 待裁决、竞品参考 |

## 2. 一页裁决摘要（最终口径）

| # | 裁决 |
|---|---|
| D1 | **1000 = 项目总配额 N，含主图**：主图马赛克 ≤ 1 主图 + 999 素材；照片墙 ≤ 1000。`V`=当前有效；`P=V−1`（主图可用时）；导入失败不计入 N，单独计数。 |
| D2 | 两模式同入 MVP：**主图马赛克为主**（自动规则网格 + CIELAB ΔE76 确定性贪心近色匹配，每素材至多一次），照片墙轻量（1–1000 张规则网格、间距/背景/画幅/打乱）。创建时定模式，不做项目内切换。 |
| D3 | 主图马赛克需 V ≥ 4（主图 + ≥3 素材）；照片墙 1 张即可。换主图：新照片占配额，旧主图回素材池、N 不变。 |
| D4 | 密度 低 1/4、中 1/2、满 1/1（默认满）；实际网格与使用数由公式给出并在 UI 展示；MVP 不做重复使用素材（P1）。 |
| D5 | 导出 **JPEG q92** 单静态图；长边档 **4096/3072/2048**，按内存档默认最高可用；OOM 自动降档重试；不声称原始分辨率/无损。 |
| D6 | 预览与导出共享唯一 `RenderPlan`；只有 `Ready` 计划可导出；生成中/已过期/失败旧结果绝不冒充新结果；素材缺失时预检阻断，不输出带占位/黑块的「成功图」。 |
| D7 | 导入生成**应用私有工作副本**（长边 ≤2048、q90、方向烘焙、去 EXIF/GPS、透明合成白底）；**不持久化来源 URI**，仅存来源 URI 的 SHA-256 哈希用于去重；删原图不破坏项目。取代 t1 的持久 URI 方案。 |
| D8 | **不引入 WorkManager / 前台服务 / 通知权限**。导入/生成/导出用应用作用域协程；后台仅在进程存活时尽力继续（无通知承诺）；进程死亡后启动清理临时与 pending 文件并显示「上次导出被中断，未完成」，可重试；MVP 不做断点续导。修正 t3「后台继续 + 通知」的 P0 承诺。 |
| D9 | MVP 无撤销栈：二次确认 + 保留上次成功预览并标明状态 + 可重试/降级；其余编辑深度见 t3 P1。 |
| D10 | 应用自身零网络权限、零遥测、零账号；系统选择器可能选到云端条目，离线时标「不可用」+ 重试/移除，不静默替换；隐私文案只用门禁可证明的措辞。 |
| D11 | 零权限导出：API 29+ 默认 MediaStore `Pictures/PhotoMosaic/`（`IS_PENDING` 原子转正）；SAF 全版本可选；**API 28 仅 SAF**。分享仅用户触发，对 `outputUri` 直接 `ACTION_SEND` + 临时读授权，无 `FileProvider`、无额外副本。 |
| D12 | 无设备环境只承诺可本机验证的项：构建、Room schema 生成、JVM 单测、lint、release APK 静态门禁；`[DEVICE]` 项显式登记为待执行，**未跑不得写通过**。 |

## 3. 冻结的基线（详见综合报告 §5 与契约 §2）

- 平台：**minSdk 28 / compileSdk 37（本机 android-37.2）/ targetSdk 37**；单 `:app` 模块，`namespace/applicationId = com.faketoys.photomosaic`，仓库顶层新目录 `photomosaic/`。
- 工具链：AGP **9.5.3**、Gradle **9.9.4**、内建 Kotlin **2.5.0**（2026-12-02 发布）、KSP **2.3.16**、Compose BOM **2026.12.00**（Compose UI/Runtime/Animation 1.13.1）、Room **2.8.5**、DataStore **1.3.0**、Coil **3.7.0**、activity-compose **1.13.1**、lifecycle **2.11.1**、core-ktx **1.20.0**、coroutines **1.11.0**（2026-05-08）、JUnit **4.13.2**。
- 明确不采用：WorkManager 2.12.0（2026-09-23 stable，但引入权限/组件且 t2 黑名单）、security-crypto 1.1.0（已弃用）、navigation-compose 2.10.2（非必需）、photopicker 1.0.0-beta01（仅预发布）、运行时 ExifInterface、任何网络/遥测/广告/WebView 库、任何 `coil-network-*`。
- 版本日期核验状态：仅三路调研确认的日期写出具体日（Kotlin 2.5.0、coroutines 1.11.0、WorkManager 2.12.0）；其余为 2027-01-02 官方 Maven 元数据/发布页最新稳定并标「发布日期未逐一核实」；不把版本号中的月份当作发布日期。最终版本以 `photomosaic/gradle/libs.versions.toml`（契约 §2.2）为准。

## 4. 目录与文件所有权（ADR-011 / 契约 §1、§12）

| 角色 | 负责路径 | 交付 |
|---|---|---|
| t5 骨架 | `photomosaic/` 全部构建文件、`app/src/main/AndroidManifest.xml`、`res/xml/*`、`contract/**`、`di/AppContainer.kt`、`platform/AndroidDeviceProfileProvider.kt`、`ui/PhotoMosaicRoot.kt`、各占位实现类、`implementation-notes.md` | 可编译工程 + 冻结契约 + 占位实现 + 本机 `assembleDebug/testDebugUnitTest/lintDebug` 通过 |
| t6 数据/导入 | `data/**`（Room 实体/DAO/DB、仓库、设置、`FileWorkingCopyStore`、`DefaultImportCoordinator`、`WorkingCopyEncoder`、`app/schemas/**`） | 真实实现 + 数据层单测 |
| t7 引擎/渲染/导出 | `engine/**`（纯 Kotlin）、`media/**`、`render/**`、`export/**` | 真实实现 + 引擎/导出单测（含全 P 快照、Lab 基准、OOM 降档、journal 恢复） |
| t8 UI | `ui/**`（`PhotoMosaicRoot.kt` 起）、`res/values/strings.xml` 追加 `ui_` 键 | 全部屏幕/ViewModel/交互与文案 |
| t9 验证 | `verification/**`、`app/src/test/**/acceptance/**`、`docs/work/photomosaic/verification-report.md` | 静态门禁脚本、验收测试、构建/lint 证据、`[DEVICE]` 待办清单 |

并行规则：t6/t7/t8 只依赖 `contract/` 与冻结构造签名，不改 `contract/`、`AppContainer.kt`、构建文件；缺口报队长，由队长协调 t5 修订契约并通知所有受影响方。t8 依赖 t5 占位即可开发，不等待 t6/t7。

## 5. 当前验证状态（t9 历史证据保留；t11/t12 修复复验与 t13 口径）

> 完整证据、命令、数值与未验证清单见 [verification-report.md](verification-report.md)。

| 项 | 状态 | 证据 |
|---|---|---|
| 工具链组合（JDK 17 + Gradle 9.9.4 + AGP 9.5.3 + Kotlin 2.5.0 + Compose BOM 2026.12.00 + Room 2.8.5） | **已由 t9 独立复跑验证** | `tmp/t9-logs/gradle-full.log`、`gradle-final.log`（gitignored） |
| 构建（clean + assembleDebug + assembleRelease + testDebugUnitTest + lintDebug，offline） | **通过**：退出码 0；debug APK 39,307,440 B、release unsigned 29,877,289 B | `tmp/t9-logs/gradle-full.status` |
| JVM 单测 | **通过**：122 项，0 失败 / 0 错误 / 0 跳过（原有 97 + t9 新增 25） | `app/build/test-results/testDebugUnitTest/TEST-*.xml`、`tmp/t9-logs/test-inventory.txt` |
| lintDebug | **通过**：0 error、32 warning（19 条未使用字符串等，均不阻断 H08） | `app/build/reports/lint-results-debug.{txt,xml,html}` |
| H02/H03 权限与备份/迁移 XML、H04 依赖、H05 静态隐私扫描、H07/H09 | **STATIC/BUILD 通过**：仅自有签名级 `DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`；debug/release 打包 xmltree 与源码一致；172 模块黑名单 0 命中；扫描 0 命中；engine 无 android import | `tmp/t9-logs/apk/`、`deps-summary.txt`、`static-scan.txt`、`strings-privacy.txt` |
| F06–F10、F16、P01–P02（引擎/生成状态机/缓存） | **t9 新增 25 项 JVM 测试全部通过** | `verify.EngineVerificationTest`(13)、`GenerationCoordinatorVerificationTest`(7)、`PreviewCacheVerificationTest`(5) |
| **P1 已修复并复验**：取消导出后立即重启，旧运行异步清理删除新运行共享 journal（t9 已复现的缺陷） | **已修复（t11 修复、t12 独立复评确认）**；保留 t9 历史复现证据 | `verification-report.md` §4.1 末尾复验注记、`review-round2-report.md` §2、`DefaultExportCoordinatorTest` 门控回归 |
| 真机/模拟器、Android 17 memory limiter、备份/迁移、MediaStore/SAF 实写、1000 张真机压力、正式签名 | **未执行/未验证**（无设备；本地 release 未签名，不满足发布签名 D13） | 验收标准 §5、§7；`verification-report.md` §5 |
| 三路调研原文 | 未改动（t9 仅新增测试、报告与本索引更新） | `git status` |

> 当前统一判定（t11/t12 修复复验后，t13 同步）：**P1 已修复；本机门禁通过；`[DEVICE]` 全部未验证，仍不得宣称真机产品验收通过**。上表 02:45–03:10 数值为 t9 历史证据；t12 复评的 127 项 JVM 测试、0 失败/0 跳过、lint 0 error 与门控回归见 `review-round2-report.md` §1–§3；t13 修复 SAF 提交门（F-05）后复跑全量门禁。t9 当时未修改任何生产代码；t11/t13 的修复与真机验证边界见 `verification-report.md` §4.1 末尾注记。

## 6. 变更控制与待办

- **变更控制**：硬约束 H1–H8、计数口径、契约公共 API/数据模型、版本目录、DB schema v1、导出格式/档位、隐私 XML 的修改，须报队长；由 t4 修订 ADR（新增条目或 `Supersedes`）并递增契约版本，再同步需求/验收/受影响实现方（契约 §13）。实现期发现契约缺口同样先报告，不各自解释。
- **t4 交接给 t5 的第一件事**：按契约 §1/§2/§12 建工程、原样落盘 `contract/` 与占位实现、记录实际插件 DSL 与探针差异，并跑通三条 Gradle 任务。
- **t9 必须报告的三类结果**：本机通过（JVM/STATIC/BUILD）与未执行（DEVICE）分开列；`skipped` 不算通过；模拟/注入不得写成真机结果。
- **P1 候选**（不阻塞）：断点续导（需重评零权限后台方案）、PNG/WebP、素材重复使用次数、点格看原图、照片墙拖拽排序/单格取景、主图马赛克锁格换图、撤销重做、搜索筛选、模式转换、自定义背景、9:16/原始画幅、内容哈希去重、API 37.2 内存预算档位、真机性能仪表化、Play Data Safety 与正式签名发布。

## 7. 文档维护

- 新增实现说明放 `docs/work/photomosaic/implementation-notes.md`（t5 起）；验证报告放 `docs/work/photomosaic/verification-report.md`（t9）。
- 文档中的 `{{...}}` 占位符为团队环境变量/脱敏引用，保留原样；本目录不含密钥、真实服务器地址、个人路径或环境细节。
- 抓取日期/查阅日期：2027-01-02（三路调研与 t4 综合同一工作窗口）。
