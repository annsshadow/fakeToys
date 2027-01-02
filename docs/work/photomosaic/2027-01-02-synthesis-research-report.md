# 照片马赛克画布 — 综合调研报告与需求裁决（t4 综合）

- 日期：2027-01-02 ｜ 作者：solution-architect（t4）｜ 状态：**已综合，供评审**
- 输入（三路独立调研，原文不改动）：
  - t1 [Android 媒体导入与渲染技术调研](android-media-import-render-research.md)
  - t2 [隐私、本地存储与发布合规调研](research/2027-01-02-privacy-local-storage.md)
  - t3 [产品交互竞品调研](research/2027-01-02-product-interaction-research.md)
  - 队长裁决与探针实测（消息原文）：D1 口径；AGP/Kotlin/Compose/Room/KSP 组合已在仓库 `tmp/acp-probe` 实测通过。
- 输出（本任务交付物）：本文 + [需求基线](requirements.md) + [架构决策记录 ADR-001…012](adr/2027-01-02-architecture-decisions.md) + [验收标准](acceptance-criteria.md) + [冻结工程契约](engineering-contract.md)。
- 交付声明（诚实边界）：t4 **没有**修改应用代码、没有运行设备/模拟器测试、没有新做联网抓取；版本与平台事实来自三路调研的官方页面/Maven 元数据/源码快照、队长探针日志与我用 Python 对契约中的 XML 与数值表做的离线校验。凡未实测的结论均标 `[未核实]`，并在 §10 风险登记册给出验证 owner。

## 1. 执行摘要

1. **产品**：为 fakeToys 新增纯本地 Android 照片马赛克/拼贴应用，默认中文 UI，工作名「照片马赛克画布」。MVP 同时提供两种创建模式：主推 **主图马赛克**（1 张主图 + 最多 999 张素材，自动规则网格 + 颜色匹配），辅以轻量 **照片墙拼贴**（1–1000 张照片规则排版）。不是拼图游戏，不做隐私打码；不做自由拼贴/贴纸/滤镜/登录/云同步。
2. **四条硬约束的落地**：
   - **1000 张**：项目总配额 N ≤ 1000（含主图）→ 主图马赛克 ≤ 1 主图 + 999 素材；照片墙 ≤ 1000。分批系统选择器导入，动态批次上限 `min(剩余名额, 平台上限)`，绝不做「1000 素材 + 额外主图」。
   - **不联网**：release 合并清单零 `INTERNET`/网络状态/AD_ID 等权限；不引入任何网络库、WebView、遥测、广告、推送、云同步；静态门禁直接检查产物。
   - **不云备份**：`allowBackup=false` + `fullBackupContent` + `dataExtractionRules`（cloud-backup / device-transfer / cross-platform-transfer 三段 × 9 个 domain 全排除）+ `hasFragileUserData=false`；`android:debuggable=false`、`usesCleartextTraffic=false`。
   - **本地导出**：只导出到用户可见位置——API 29+ 默认 MediaStore `Pictures/PhotoMosaic/`（`IS_PENDING` 原子转正），SAF 全版本可选；**API 28 仅 SAF**，从而全 minSdk 范围零存储权限。导出为用户触发的单向边界，应用不自动删除/上传导出物。
3. **架构一句话**：单 `:app` 模块、包名 `com.faketoys.photomosaic`，手工 DI；`contract/` 冻结公共契约；t6 数据/导入（Room + DataStore + 私有工作副本 + 流式导入协调器）；t7 纯 Kotlin 引擎（规则网格、CIELAB ΔE76、确定性贪心、`RenderPlan`）+ 三级内存管线（Coil 列表缩略图 / 自研硬件位图 L2 有界 LRU / 软件流式 L3 导出）；t8 Compose UI；t9 静态门禁与验收测试。
4. **版本策略**：在「兼容且可编译」前提下取当前最新稳定版并锁定——AGP 9.5.3、Gradle 9.9.4、内建 Kotlin 2.5.0、Compose BOM 2026.12.00、Room 2.8.5 + KSP 2.3.16、minSdk 28 / compileSdk 37 / targetSdk 37。该组合已由队长探针验证 `assembleDebug` 通过且 Room KSP 生成成功；未使用任何已弃用 API 作为方案基础（详见 §5、ADR-001）。
5. **最重要的三个裁决**：
   - **导入模型改用 t2 的「应用私有工作副本」**（长边 ≤2048、JPEG q90、方向烘焙、去元数据、透明合成白底），不再依赖 1000 个持久化来源 URI；项目与来源解耦，删除原图不破坏项目。
   - **不引入 WorkManager / 前台服务 / 通知权限**。导出由应用进程作用域协程协调器执行；离开应用只在进程存活时尽力继续；进程死亡后启动即清理临时/pending 文件并显示「上次导出被中断，未完成」，MVP 不做断点续导。这明确修正了 t3 中「后台继续 + 通知」的 P0 承诺。
   - **导出为单片软件位图 + 共享 `RenderPlan` 的流式逐格解码绘制**，JPEG q92，长边档位 4096/3072/2048（默认本机最高可用，OOM 自动降档重试，仍失败则明确报错）。预览与导出共享同一套几何/取景/匹配指令，保证「同一张照片不会在预览是 A、导出变 B」。

## 2. 方法与证据等级

| 等级 | 含义 | 例子 |
|---|---|---|
| `[官方]` | 官方发布说明/文档/Release/源码直接陈述 | Kotlin 2.5.0 发布日 2026-12-02；coroutines 1.11.0 2026-05-08；WorkManager 2.12.0 stable 2026-09-23 |
| `[基线]` | 本机工具链实测或团队既定基线 | AGP 9.5.3 + Kotlin 2.5.0 + Compose BOM 2026.12.00 + Room 2.8.5 + KSP 2.3.16 `assembleDebug` 通过；minSdk 28 / compileSdk 37.2 / targetSdk 37 |
| `[元数据]` | Google Maven / Maven Central 最新非预发布版本元数据（2027-01-02） | Room 2.8.5、DataStore 1.3.0、Coil 3.7.0、activity 1.13.1、lifecycle 2.11.1、core-ktx 1.20.0 |
| `[未核实]` | 合理推断/官方文档冲突/仅部分证据，需真机或进一步查证 | 导出编码器临时内存；`cross-platform-transfer` 在 AOSP 快照的解析；AndroidX 注入的签名权限；Android 17 memory limiter 阈值 |

调研方法回顾：t1 以 Android 官方文档 + AOSP 源码 + 版本发布页为主，给出内存公式与流水线；t2 以权限/备份/存储/Play 政策文档 + AOSP `UriGrantsManagerService`、`FullBackup` 等源码 + 依赖元数据为主；t3 对 10+ 竞品/开源项目做功能与交互归纳，并结合 1000 张边界推演状态机。三路的冲突不以折中措辞掩盖，逐条裁决见 §9。

## 3. 产品结论（来自 t3，经 t4 裁决）

### 3.1 定位与范围

- **定位**：纯本地「选照片 → 自动排版/匹配 → 预览 → 导出静态图」的照片马赛克画布。用户价值：远看是主图/秩序、近看是每张独立照片；无需登录、不上传、弱网/飞行模式可用。
- **两种模式**（创建时确定，MVP 不支持项目内切换）：
  - **主图马赛克**：先选 1 张主图再进入工作区；最多 1 主图 + 999 素材，满密度默认，每张素材至多一次，颜色匹配近色放一起；< 4 张有效照片（主图 + ≥3 素材）不可生成并明确提示差几张。
  - **照片墙拼贴**：1–1000 张直接成规则网格；可调画幅、间距（紧=0 / 标准 / 宽松）、背景（纸白/暖米/浅灰/近黑）、打乱；无主图/密度。
- **文案与命名**：避免把本应用单独称作「拼图」；使用「主图马赛克」「照片墙拼贴」「画幅」「细节密度」「导出并保存」等；隐私承诺只用可被门禁证明的措辞（见 §7）。`[t3]`
- **MVP（P0）**：本地项目库（自动保存、重命名、删除确认、重开恢复）；分批导入与素材池（计数、去重、失败明细、批量移除、清空二次确认）；两种模式参数化自动生成；预览（适配屏幕、缩放平移、双击细节、旧预览标明状态）；导出（档位与真实 W×H、进度、取消、成功明细、失败分类与重试、分享仅用户触发）；恢复与降级契约（[需求基线](requirements.md) §5）。
- **P1（不阻塞 MVP）**：素材可重复使用并显示次数、点格子看原图、照片墙拖拽排序/单格缩放/换图/圆角、主图马赛克锁格换图、撤销重做、搜索筛选、模式转换、自定义背景、9:16/原始画幅、PNG 输出、内容哈希去重、后台断点续导、API 37.2 内存预算档位。
- **非目标**：拼图游戏/隐私打码；自由拼贴/贴纸/文字/模板/滤镜；AI 生成；在线/云/账号/同步/广告/遥测；编辑原图或写回 EXIF；视频/GIF/PDF/CSV/打印；一次性选 1000；无限分辨率/20K/TIFF/专业色彩管理；iOS；项目导入导出/备份恢复/云同步；完整撤销栈。

### 3.2 用户旅程与状态机（摘要）

1. 首页/项目库 → 新建 → 选择模式 → 主图马赛克先选主图（单选）或照片墙直接进工作区。
2. 工作区按 `nextBatchLimit(remaining)` 打开系统 Photo Picker，分批追加至 N=1000；即时显示 `已添加 N/1000`、`有效 V`、`不可用 k`、`导入失败 k`（+ 重复/超配额数）。到 1000 后禁用添加并说明，仍可管理/移除。
3. 调整参数 → 生成状态机 `待生成 → 生成中 → 已就绪 / 已过期 / 失败`；旧成功结果保留并明确标注，旧结果绝不冒充新结果、绝不用于导出。
4. 预览：整幅适配 → 双指缩放/平移 → 双击适配/细节；细节按视口请求瓦片，缩放不改变参数。
5. 导出：仅 `已就绪` 可用 → 选择本机可用档位（默认最高）→ 进度（准备/渲染/保存阶段，格数单调）→ 取消或完成 → 成功页显示真实位置、W×H、格式、文件名、缩略图与「分享」（用户触发系统分享）→ 返回编辑。失败给中文原因与可执行动作；不产生「假成功」文件。

### 3.3 产品决策 D1–D12（最终口径）

| # | 议题 | 裁决 | 依据/影响 |
|---|---|---|---|
| D1 | 1000 的口径 | **项目总配额 N ≤ 1000，含主图**：主图马赛克 = 1 主图 + ≤999 素材；照片墙 ≤1000。`V`=当前有效（可解码）≤N；`P`=V−1（主图可用时）；导入失败不计入 N，单独计数展示 | 队长裁决；t3 D1 建议；影响所有计数 UI、导入上限、测试边界 |
| D2 | 模式范围 | 两模式同入 MVP，主图马赛克为主、照片墙轻量；项目创建时定模式，不做项目内切换 | t3 D2；避免主流程膨胀 |
| D3 | 最低可用数与换主图 | 主图马赛克需 V ≥ 4（主图 + ≥3 素材）；照片墙 1 张即可。替换主图：新照片占用配额（若为新导入则 N+1），旧主图回到素材候选池、N 不变；重新校验 1000 | t3 D3/D10；防「素材 999 + 新主图 1000 之外」 |
| D4 | 密度与使用次数 | 低 1/4、中 1/2、满 1/1（默认满）；每个素材至多使用一次，U=G≤P；UI 显示实际网格与 `本次使用 U / 候选 P 张`；重复使用列 P1 | t3 D4；MVP 匹配为确定性贪心（非全局最优，不宣传最优） |
| D5 | 导出格式与档位 | **JPEG q92**，单张静态图、无水印；长边档位 4096（高清）/3072（均衡）/2048（省内存），按设备内存档默认最高可用；每档显示真实输出 W×H；OOM 自动降一档重试，最终失败明确报错；不声明原始分辨率/无损 | t1 估算 + t3 D5；MVP 不做 PNG/WebP/多格式（P1）；FF 统一 `ExportTierPolicy` |
| D6 | 预览/导出一致性 | 两者共享同一 `RenderPlan`（背景、网格、每格照片与裁剪、取景）；差异仅在采样分辨率/压缩；`Ready` 计划是唯一可导出真相；生成中/已过期/失败旧计划不可导出；缺素材时阻止导出并提示（不画占位/黑块冒充成功） | t3 D6；覆盖 t1 A9 的「导出占位」为预检阻断 |
| D7 | 导入与来源解耦 | 选后立即校验并生成应用私有工作副本（`noBackupFilesDir/working/<projectId>/<photoId>.jpg`，长边 ≤2048、JPEG q90、方向烘焙、去 EXIF/GPS、透明合成白底）；Room 只存元数据与 `sourceUriHash`（SHA-256，仅去重）；**不持久化来源 URI、不申请持久授权**；原图删除/移动不影响项目，只有内部副本缺失/损坏才 `UNAVAILABLE` | t2 C4/C7/§4.3；**取代 t1 的「持久 URI + L3 解码原图」**；隐私与可靠性双赢 |
| D8 | 后台/中断恢复 | **不引入 WorkManager、不启前台服务、不申请通知/唤醒权限**。导入/生成/导出在应用作用域协程协调器；旋转/页面切换不中断；离开应用仅进程存活时尽力继续（无通知保证，UI 文案不承诺后台完成）；进程被杀：导入未完成行回滚、生成可重建、导出临时/pending 清理并显示「上次导出被中断，未完成」可重试；MVP 不做断点续导 | 解决 t1（WorkManager）vs t2（禁 WorkManager）vs t3（后台继续+通知）冲突；ADR-006 |
| D9 | 编辑深度与撤销 | MVP 无撤销栈：用「批量操作二次确认 + 保留上次成功预览并标明状态 + 可重试/降级」替代；照片墙只提供画幅/间距/背景/打乱/批量移除；其余编辑能力 P1 | t3 D8；控制范围 |
| D10 | 纯本地承诺与云来源 | 应用自身无网络权限/无网络代码/无遥测；用户可选系统相册/云盘提供方媒体，离线时云来源可能不可用 → 卡片标「不可用」+ 重试/移除，不静默替换；不声称「所有可选照片都在本机」，只声称系统选择器交付后应用私有副本本地保存 | t2 C1–C7、D9；t3 D9/D10；文案门禁见 §7 |
| D11 | 零权限导出与分享 | API 29+ 默认 MediaStore；SAF `ACTION_CREATE_DOCUMENT` 全版本可选；**API 28 只走 SAF**（MediaStore 在 28 需 `WRITE_EXTERNAL_STORAGE`）。每次导出新时间戳文件名，不覆盖。分享只在成功后由用户点击，对 `outputUri` 直接 `ACTION_SEND` + 临时读授权；不引入 `FileProvider`、不额外复制 | t2 C5/C7/§5；队长坚持 minSdk 28；ADR-012 |
| D12 | 无设备验证策略 | 本机可完成：编译、Room schema 生成、JVM 单测、lint、release APK 资源/清单/依赖静态门禁；不可替代的真机项（真实解码/HEIF/EXIF、硬件位图、MediaStore/SAF 写入、OOM 降档、Android 17 limiter、进程死亡、性能）显式登记为 `[DEVICE]` 并留待有设备环境执行 | 队长要求「本机可构建、可单测、可 lint」；t1/t2 未实测；H8 |

## 4. 综合需求视图（详见 [requirements.md](requirements.md)）

| 域 | 关键需求 ID | 验收要点 |
|---|---|---|
| 项目库 | FR-PROJ-01…06 | 新建/自动保存/重命名/删除确认/重开恢复；旋转与进程重启后模式、主图、参数、照片、最后成功预览（可由 `RenderPlan` 重建）一致；删除项目只清应用数据 |
| 导入与素材池 | FR-IMP-01…12 | 动态批次上限；取消保留已选；重复 URI 忽略；超配额按返回顺序接收至上限并报告；失败逐项隔离；1000 后禁用添加；删除/清空确认；不可用可重试/移除；工作副本规范与启动恢复 |
| 主图马赛克 | FR-MOS-01…07 | 主图选择/替换；画幅与焦点；三档密度；V≥4；确定性；每素材至多一次；`U=G`、网格实际展示；失败可恢复 |
| 照片墙 | FR-WALL-01…04 | 1–1000；规则网格等高行/等宽行内格；间距外边距=内间距；四背景；确定性打乱；无空洞/重叠/拉伸 |
| 预览 | FR-PREV-01…03 | 适配/缩放/平移/双击/重置；视口按需瓦片；旧结果状态明确；预览/导出一致 |
| 导出 | FR-EXP-01…10 | 仅就绪计划可导；档位真实尺寸与默认最高；JPEG q92；进度/取消；成功明细真实；失败分类；自动降档；中断恢复；仅用户触发分享 |
| 可靠性与纯本地承诺 | FR-REL-01…03、FR-LOC-01…02 | 失败/恢复语义；状态与旧结果可见性；零权限、无联网、备份三段排除、无遥测、导出即边界、删除/卸载语义、准确文案 |
| 非功能 | NFR-01…07 | 本机可构建/测试/lint；内存预算；响应进度；确定性；可访问性；i18n 基础；可维护性 |

需求全文（含冻结计数口径、失败与恢复语义、范围）见 [requirements.md](requirements.md)；量化阈值见 [acceptance-criteria.md](acceptance-criteria.md)。

## 5. 版本矩阵与核验（冻结快照 2027-01-02）

### 5.1 采用

| 组件 | 版本 | 依据与核验状态 | 用途 |
|---|---|---|---|
| AGP | **9.5.3** | `[元数据]` Google Maven 最新稳定；`[基线]` 探针 `assembleDebug` 通过；官方 [AGP 9.5.0 发布说明](https://developer.android.com/build/releases/agp-9-5-0-release-notes) 的兼容上限/最低 Gradle/JDK 约束适用。9.5.3 具体发布日未核实 | 构建 |
| Gradle | **9.9.4** | `[基线]` 本机工具链与探针；与 AGP 9.5.3 配套可编译 | 构建 |
| JDK | 运行 25.0.5+8；编译目标 17 | `[基线]` 工具链；AGP 9.5 最低 JDK 17；Kotlin/Java 目标 17 | 构建 |
| Kotlin | **2.5.0**（2026-12-02） | `[官方]` GitHub Release；AGP 9 内建 Kotlin，不另应用 kotlin-android；Compose 编译器插件同版本 | 语言/Compose |
| KSP | **2.3.16** | `[元数据]` 最新稳定；`[基线]` 与 Room 2.8.5 探针生成通过 | Room 注解处理 |
| Compose BOM | **2026.12.00** | `[元数据]` 最新稳定；`[基线]` 探针编译通过；[官方 BOM 映射](https://developer.android.com/develop/ui/compose/bom/bom-mapping) 对应 Compose UI/Runtime/Animation **1.13.1**；BOM 要求 compileSdk ≥ 37.1、AGP ≥ 9.2.0。发布日期未核实 | UI 运行时 |
| compileSdk / targetSdk / minSdk | **37 / 37 / 28** | compileSdk 37 本机安装 android-37.2（SDK Extension 24）；队长裁决 minSdk 28；API 28 提供 `ImageDecoder`、硬件位图、HEIF 8-bit 解码能力（设备可选） | 平台 |
| AndroidX Room | **2.8.5**（runtime/ktx/compiler） | `[元数据]` 最新稳定；`[基线]` 探针 | 项目/照片元数据 |
| DataStore Preferences | **1.3.0** | `[元数据]` 最新稳定 | 小设置 |
| Coil | **3.7.0**（`coil-compose`） | `[元数据]` 最新稳定；POM 无 okhttp/ktor 传递依赖；仅本地 File 加载并显式磁盘缓存到 `cacheDir/image_cache` | 列表缩略图 L1 |
| AndroidX Activity Compose | **1.13.1** | `[元数据]` 最新稳定 | 单 Activity/Compose/Photo Picker 结果合同 |
| Lifecycle runtime/viewmodel-compose | **2.11.1** | `[元数据]` 最新稳定 | 状态收集 |
| core-ktx | **1.20.0** | `[元数据]` 最新稳定 | 基础 KTX |
| kotlinx-coroutines | **1.11.0**（Android + test，2026-05-08） | `[官方]` GitHub Release 最新稳定 | 并发/测试 |
| JUnit | **4.13.2** | `[元数据]` 测试 | JVM 单测 |
| Build-Tools / Platform-Tools / Android CLI | 37.0.0 / 37.0.3 / 24 | `[基线]` 工具链 | 构建/aapt2/adb（设备阶段） |

> 版本解读纪律：上表「发布日期」只在三路调研确认的条目写出具体日期；其余标注「最新稳定元数据，发布日期未逐一核实」，不猜测、不用版本号里的月份冒充发布日期。最终以 `gradle/libs.versions.toml` 为准（[工程契约 §2.2](engineering-contract.md)）。若实现期出现更新的稳定版，需走契约 §13 变更控制并重新做兼容探针，不得静默升级。

### 5.2 评估后不采用

| 组件/方案 | 版本或现状 | 不采用原因 |
|---|---|---|
| WorkManager | 2.12.0（2026-09-23 stable） | 需要额外组件/权限（FGS、通知）与复杂度，违背零权限与 t2 黑名单；2.12.0 FGS 变更未核实；改用应用作用域协程 + journal（D8） |
| security-crypto | 1.1.0 | 官方已弃用；MVP 不需要独立加密（平台沙箱 + FBE 即可，FBE 未单独核实） |
| navigation-compose | 2.10.2 | MVP 屏幕少（首页/编辑器/素材池/导出结果），状态驱动切换即可减少依赖；并非使用旧版 |
| ExifInterface（运行时） | 1.4.2 | 导入用 `ImageDecoder` 烘焙方向且输出不写 EXIF；仅 `[DEVICE]` 验证工具可在 `androidTest` 使用（不进入 release） |
| AndroidX Photo Picker (`photopicker`) | 1.0.0-beta01（仅预发布） | 嵌入式选择器非 MVP；使用平台 `PickMultipleVisualMedia` 系统 UI，零依赖 |
| OkHttp/Retrofit/Ktor/Glide/WebView/Firebase/Sentry 等 | — | 黑名单：网络、遥测、崩溃上报、广告、远程配置、WebView 全部禁止 |
| navigation / material icons extended 等 | — | 非必需；图标用内置核心图标/文字按钮 |

## 6. 架构总览

```text
┌──────────────────────────── UI 层 [t8] ────────────────────────────┐
│ Compose screens + ViewModels（PhotoMosaicRoot）                    │
│  项目库 / 创建 / 编辑器（预览画布 + 参数面板）/ 素材池 / 导出面板    │
└───────▲────────────────▲──────────────────▲────────────────▲──────┘
        │ state          │ actions          │ state          │ get()
┌───────┴───────┐ ┌──────┴──────────┐ ┌─────┴──────────┐ ┌───┴──────────────┐
│ ImportCoord.  │ │ GenerationCoord.│ │ ExportCoord.   │ │ PreviewTileProv. │
│ [t6]          │ │ [t7]            │ │ [t7]           │ │ [t7]             │
└───┬──────┬────┘ └───┬─────────┬───┘ └─┬────────┬─────┘ └───┬──────────────┘
    │      │          │ use     │        │        │           │ ImageDecoder
    │      │    ┌─────▼──────┐  │  ┌─────▼─────┐  │           │ ALLOC_HARDWARE
    │      │    │ engine/    │  │  │ render/   │  │           │ 有界 LruCache
    │      │    │ 纯 Kotlin  │  │  │ Canvas 绘制│  │           │ (L2)
    │      │    │ 网格/颜色/ │  │  └─────┬─────┘  │           │
    │      │    │ 匹配/Plan  │  │        │        │           │
    │      │    └────────────┘  │        │        │           │
┌───▼──────▼─────────┐          │        │   ┌────▼───────────▼────┐
│ WorkingCopyStore   │          │        │   │ ExportPublisher     │
│ noBackupFilesDir/  │◄─────────┴────────┘   │ MediaStore(29+) /   │
│ working/<proj>/... │  fileFor(photoId)      │ SAF Document        │
└────────────────────┘                        └─────────┬───────────┘
┌────────────────────┐   ┌──────────────────┐           │
│ RoomProjectRepo    │   │ SettingsRepository│   Pictures/PhotoMosaic/
│ Room 2.8.5 元数据  │   │ DataStore 小设置   │   或用户选择位置（成品）
└────────────────────┘   └──────────────────┘
```

- **单一绘制真相**：`engine` 生成 `RenderPlan`（背景 op + 每格 `dst`/`srcCrop`/`photoId`）。`GenerationCoordinator` 跑完主图取色 + 素材签名 + 贪心匹配后发布 `Ready(plan)`；预览按 `plan` 绘制并只用 L2 瓦片；导出把同一 `plan` 逐格用软件位图渲染到输出位图。画面内容的任何变化（主图、参数、照片有效集合）必然产生新 `plan`；旧 `plan` 的状态被标 `Stale`，导出入口仅接受 `Ready`。
- **数据与文件分离**：Room 只存项目/照片/参数元数据；像素在工作副本文件；缩略图与导出临时物在 `cacheDir` 可被系统回收；导出成品在用户空间。`ProjectSummary` 的 `acceptedCount/validCount/coverPhotoId` 由仓库投影计算。
- **依赖方向**：`ui → contract`；`data/import/render/export → contract`；`engine → 无 Android 依赖`。`AppContainer` 是唯一组装点，t5 冻结构造签名，t6/t7 在各自文件替换占位实现；t8 只依赖 `contract` + `AppContainer`。
- **为什么不用 ViewModel 持有位图/任务**：协调器为应用作用域单例，屏幕旋转/导航不丢任务；ViewModel 只收集 `state` 与转发动作；位图缓存归 `PreviewTileProvider` 统一记账与 `trim`。
- **为什么自研 L2/L3 而不用 Coil 直接导出**：Coil 面向 `Image` 展示，尺寸/内存策略不可控；导出需要单软件位图、逐格按目标像素解码、可降档重试、不能混入硬件位图。Coil 只负责列表缩略图（L1）并强制本地磁盘缓存目录。

关键设计决策全文见 [ADR-001…012](adr/2027-01-02-architecture-decisions.md)，这里仅列索引：001 平台/版本；002 导入模型；003 隐私硬边界；004 解码与内存；005 导出格式/分辨率；006 导出执行/失败恢复；007 数据载体；008 工作副本规范；009 生成算法/一致性；010 依赖白名单；011 并行交付/所有权/无设备验证；012 导出目的地与分享。

## 7. 硬约束与隐私落实矩阵

| 硬约束 | 需求 | 设计/实现（见工程契约） | 可执行验证 | 状态 |
|---|---|---|---|---|
| H1 最多 1000 张（总数含主图） | FR-IMP-02/03、FR-MOS-01、FR-WALL-01 | `MAX_PHOTOS=1000`；导入登记预留名额；替换主图校验；引擎 `V−1` | JVM：ImportPlanner/Room/仓库边界 999/1000/1001（AC-H01、AC-F03、AC-F05、AC-F07）；contract 常量；UI 文案 | 契约冻结；实现待 t6/t7/t8 |
| H2 不联网 | FR-LOC-01、FR-REL-03 | 零权限清单；依赖白名单；无网络代码；`exported=false` 最小面 | t9 静态门禁解析 release APK `aapt2 dump permissions` + 依赖图 + 源码禁入；`[DEVICE]` 飞行模式全流程 | 设计冻结；t9 门禁待写 |
| H3 不云备份/不迁移 | FR-LOC-02 | 三份 XML + manifest 四属性 + debug 关闭 | JVM 解析源 XML 与 APK 内 `res/xml/*` 双重校验；`[DEVICE]` bmgr/备份排除 | 设计冻结；XML 已离线 ElementTree 解析通过 |
| H4 本地导出 | FR-EXP-01…10、FR-LOC-01/02 | 单软件位图 JPEG q92；MediaStore/SAF；`IS_PENDING`；journal 清理；无 EXIF/GPS | `[JVM]` 档位/状态机/错误映射；`[DEVICE]` 真实写入/无 GPS Exif/清理 | 设计冻结 |
| H5 权限最小化（零权限） | FR-IMP-01、FR-EXP-02/03、FR-LOC-01 | manifest 不声明权限；API28 SAF；选择器零权限；分享靠 URI 授权 | 静态门禁（仅允许 AndroidX 自签名组件权限，若出现须记录）；设备运行时确认 | 设计冻结 |
| H6 纯本地无遥测 | FR-LOC-01、FR-REL-03 | 依赖/代码禁入；文案只用可证明措辞；无账号/广告 | 依赖图 + 源码 grep；文案审查清单 | 设计冻结 |
| H7 最新稳定且核实 | ADR-001、§5 | 版本目录锁定；依据标注；预发布只用平台系统 Photo Picker（非库） | t9 对比版本目录与本文 §5；构建探针 | 已核验（日期见 §5） |
| H8 本机可构建/单测/lint | NFR-01、D12 | 纯引擎与策略可在 JVM 测；Android 专属适配器小且隔离；无设备验证矩阵 | 本机 Gradle 命令；验收 `[JVM]/[STATIC]/[BUILD]` | 探针已证组合可行；应用骨架待 t5 |

**隐私承诺文案边界**（只能使用左列）：
- 可说：「不申请网络权限，应用不联网」「不含广告、统计或崩溃上报 SDK」「项目与照片副本仅保存在应用私有存储，并已排除系统云备份与设备迁移」「只有你主动导出或分享时，图片才离开应用私有目录」「导出的重新编码图片不写入 EXIF/GPS」。
- 不可说：「数据绝不可能泄露」「删除了项目就等于销毁了所有副本」「离线也能打开云端相册的照片」「100% 匿名/取证级擦除」「原始分辨率/无损导出」（除非 UI 显示的实际尺寸等于来源尺寸且确为无损——MVP 不满足）。
- 需解释：系统 Photo Picker 由系统提供，可选云端相册条目；离线时云来源可能不可用（卡片显示不可用，不静默替换）；导出的文件进入系统相册后可能被用户自己的相册云同步；应用无法控制，也不自动上传。

## 8. 性能与内存预算

### 8.1 为什么不能整图常驻

- ARGB_8888 每像素 4 字节：单张 4000×3000 = 45.8 MiB；1000 张全解码 ≈ 45.8 GiB；即使 1000 张 128px 小图也 62.5 MiB。官方缓存上界 `state_multiplier × min(2×w×h×4, 0.20×memoryClass)` 在 1080×2400、256 MiB 设备上 ≈ 19.8 MiB，小于 1000×128px 全量缓存，因此必须分桶按需、按预算淘汰（[ADR-004](adr/2027-01-02-architecture-decisions.md)）。

### 8.2 三级管线与预算

| 层 | 职责 | 解码/内存 | 预算与淘汰 | owner |
|---|---|---|---|---|
| L1 列表缩略图 | 项目池/素材池网格 | Coil 3.7.0 `AsyncImage`；默认硬件位图（API 26+）；`ImageDecoder` 源 | Coil 内存缓存 + 磁盘缓存显式 `cacheDir/image_cache`（可被系统回收）；虚拟化列表只组合可见项 | t8（配置）/t5 容器 |
| L2 预览瓦片 | 预览画布可见格 | `ImageDecoder` `setTargetSize` + `ALLOCATOR_HARDWARE`（失败回退软件），桶 96/192/384 | 自管有界 LRU，键 `(projectId,photoId,bucket)`；字节=宽×高×4；`budget = min(0.75 × official, 32 MiB)`；`trim(level≥10)` 降至 50%，`≥20` 清空；只加载可见 + 少量预取，解码并发 ≤2（`limitedParallelism(2)`） | t7 `PreviewTileProvider` |
| L3 导出解码/成图 | 导出单次成图 | 逐格软件解码 `ALLOCATOR_SOFTWARE` + LRU（≤12 MiB、≤16 项）；单张软件 ARGB_8888 输出位图 + `Canvas` | 输出：4096²=64 MiB、3072²=36 MiB、2048²=16 MiB（方图；非方图略小）；导出后 `recycle`；编码临时缓冲未量化 | t7 `ExportCoordinator`/`ExportRenderer` |

- **生成阶段**（t7）：主图工作副本一次软件解码（长边 ≤2048，≤16 MiB 瞬时），按格采样 ≤16×16 个点取 CIELAB；候选逐张 `setTargetSize(8,8)` 解码取 64 像素均值，解码并发 ≤2，逐张释放；不保留原尺寸。内存峰值 ≈ 主图瞬时位图 + 小缓存，生成结束清空。
- **导入阶段**（t6）：已解码的工作位图 ≤2048 长边（≤16 MiB）；若带 alpha 再分配一张白底合成位图（瞬时 ≤16 MiB×2），编码后立即回收；并发 2。源图超 100,000,000 像素直接 `TOO_LARGE`，避免解码炸弹。
- **导出增量峰值目标**：4096 方图 ≈ 64 MiB 输出 + L3 LRU（实际 ≤12 MiB，工作集通常 1–2 MiB）+ 编码器临时缓冲（未量化，可能数 MiB 至数十 MiB）+ 应用基线。目标为增量 ≤ 约 110 MiB（需求/验收的工程目标，**非官方保证**）。在 256 MiB memoryClass 设备上 4096 仍可能 OOM → 捕获 `OutOfMemoryError` 自动按 3072→2048 重试；仍失败则明确 `OUT_OF_MEMORY`，保留项目与草稿。
- **档位策略**（`ExportTierPolicy`，冻结）：`HIGH` 仅当非 low-RAM 且 `memoryClass ≥ 256 MiB` 且 `maxHeap ≥ 256 MiB`；`BALANCED` 仅当非 low-RAM 且两者 ≥ 192 MiB；`MEMORY_SAVER` 恒可用。默认取可用最高档。真实设备表现仍是 `[DEVICE]` 校准项。

### 8.3 延迟/吞吐目标与初始预算（需真机校准）

| 指标 | 目标（初始） | 估算来源/状态 |
|---|---|---|
| 冷启动首屏可交互 | ≤ 1.5 s（中端机） | t1 A15 建议值；`[DEVICE]` 校准 |
| 1000 张列表/素材池滚动 | 无 ANR、无明显掉帧；仅可见项解码，峰值内存受 L2 公式约束 | 设计目标；`[DEVICE]` 需 Macrobenchmark/帧指标 |
| 导入（1000 张，含 12MP 混合来源） | 并行 2 时单张 5–30 ms 仅解码估算 → 总时长以设备 I/O/编码为准；逐张落库、进度单调、可取消 | t1 粗估；工作副本还需白底合成 + JPEG 编码，`[DEVICE]` 测量 |
| 主图马赛克匹配（V=1000，G=999） | 解码/采样数十毫秒至数秒级；贪心 `O(G·P log GP)`（999×999 对 ≈ 1e6 对，JVM 排序约数百毫秒量级） | `[JVM]` 基准可在单测记录；`[DEVICE]` 端到端确认 |
| 导出 4096 方图（1000 格） | 中端机 p95 ≤ 60 s；低端机不得触发 ANR/超时假死（无 WorkManager 10 分钟限制，但进程可能被系统回收） | t1 A15 建议值；`[DEVICE]` 校准；编码 0.5–3 s 仅为编码器粗估 |

> 所有性能数字都是**目标或估算**，三路调研均未在真机验证；验收标准中相应条目为 `[DEVICE]` 或 `[JVM]` 基准记录，不得把估算写成实测。

## 9. 冲突裁决记录

| # | 冲突/缺口 | 裁决 | 理由 |
|---|---|---|---|
| 1 | t1：导入后持久化 URI 并在 L3 解码来源；t2：不依赖 1000 个持久 URI，改写私有工作副本 | 采用 t2 私有工作副本（D7/ADR-002/008） | SAF 持久授权上限 512（AOSP 源码），选后复制也符合隐私最小化与来源解耦；代价是导入时写副本的 I/O 与透明/格式归一化 |
| 2 | t1：建议 WorkManager 做后台恢复；t2：明确不使用 WorkManager 且在依赖黑名单；t3 P0：可离开页面后台继续并通知 | 不用 WorkManager/FGS/通知（D8/ADR-006）；应用作用域协程 + journal；进程死亡显式中断状态；MVP 不断点续导 | 硬约束零权限与隐私优先；WorkManager 2.12.0 FGS 行为未核实；系统可能杀进程是必须诚实展示的限制。UI 文案与验收按裁决改写（不承诺后台完成） |
| 3 | t1 A9：不支持/损坏项导出占位 + `skippedCount`；t3：缺素材时不得静默黑块/冒充成功 | 导出预检阻断 `MATERIAL_UNAVAILABLE`，不产出成功文件；生成阶段解码失败标记 `UNAVAILABLE` 并 `Failed` | 导出是不可逆的用户交付物，阻断比生成带占位的「成功图」更符合可靠性；导入失败仍在导入阶段逐项报告 |
| 4 | t1：A8 多格式（JPEG/PNG/WebP）；t3 D5：单一静态 JPEG 默认 | MVP 仅 JPEG q92（P1 再加格式） | 缩小测试面与编码路径；符合 t3 P0 与单文件导出 |
| 5 | t1：L2 桶上限 256/384 与公式示例；t3：细节查看需清晰 | 桶固定 96/192/384；requiredPx 上限落 384；视口细节仅按需加载瓦片，不常驻 1000 张 | 与 t1 建议一致并冻结到契约 |
| 6 | t2：minSdk 29 才能全版本 MediaStore 免权限；队长：保留 minSdk 28 | minSdk 28；MediaStore 仅 API 29+；SAF 全版本且 API 28 唯一 | 队长裁决 + 零权限可同时满足（D11/ADR-012） |
| 7 | t2 分享建议 FileProvider；工程契约改为直接共享 `outputUri` | 直接对导出 URI `ACTION_SEND` + 临时读授权；无 FileProvider/无额外复制 | 少一个组件与一份副本；MediaStore/SAF URI 均可授权；文档已统一（ADR-012） |
| 8 | t2 记录 DataStore 文档示例用 `device-to-device`；AOSP 常量为 `DEVICE_TRANSFER` | 必须 `<device-transfer>`；绝不写 `<device-to-device>` | 未知段被忽略可能导致该段全部**启用**备份；门禁禁止 `device-to-device` 并校验整段排除 |
| 9 | t3 命名：竞品/用户常称「拼图」；t3 建议避免单独「拼图」 | 中文名「照片马赛克画布」；模式名「主图马赛克」「照片墙拼贴」；UI 不单独用「拼图」指代产品 | 与产品能力一致，避免拼图游戏预期 |
| 10 | t1 允许导出占位/可选格式 vs t3 真实尺寸/不假成功；t2「删除所有本地数据」不清导出 | 统一：真实尺寸/位置；删除项目/清空数据不删导出物；导出成功前不得先转正 | 用户信任与边界清晰 |
| 11 | 性能数字口径：t1「4096 在低端可能很慢/OOM」vs t3「默认最高安全档」 | 最高档由 `DeviceProfile` 门槛决定 + OOM 自动降档 + 真机校准；UI 列出本机真实可用档 | 兼顾画质与稳定，不把「最高档」写成所有设备可用 |

## 10. 风险登记册（含未核实项）

| ID | 风险/未核实项 | 等级 | 缓解/验证 | owner/阶段 |
|---|---|---|---|---|
| R1 | 真实 `ImageDecoder` 行为（EXIF 3/6/8 方向、HEIF/AVIF 设备可选、动图首帧、透明 PNG、硬件分配失败回退）未在设备验证 | 高 | 契约要求软件解码用于 L3/工作副本、硬件仅 L2 且失败回退；`[DEVICE]` A7/A9、导入格式用例；`isMimeTypeSupported` 能力判断 | t9 设备阶段 |
| R2 | 4096 方图 64 MiB + 编码临时缓冲在 256 MiB heap 设备可能 OOM | 高 | 档位门槛 + `OutOfMemoryError` 捕获自动降档 + 预检/清理；`[DEVICE]` 用 Android 17 `am memory-limiter` 与真实低端机压测；编码器临时内存 `[未核实]` | t7 实现/t9 设备 |
| R3 | Photo Picker 平台上限实际值/厂商定制（AOSP 常量 100，API 可能不同）；fallback `ACTION_OPEN_DOCUMENT` 忽略上限；API < 33 动态上限回退 | 中 | 运行时 `getPickImagesMaxLimit()` + UI 回调后截断 + 回退常量 100 标 `[未核实]`；`[DEVICE]` 多 API/厂商验证；t3 文案「已选 X、加入 Y、未加入 Z」 | t6/t8/t9 |
| R4 | 1000 张导入耗时/存储（工作副本最多约 1000×数 MiB）；磁盘满/取消半成品 | 中 | 逐张落盘、`usableSpace` 预检、取消回滚未处理、启动孤儿清理；`[DEVICE]` 真实耗时/剩余空间提示文案（t8） | t6/t8/t9 |
| R5 | 应用退后台被系统杀：导出无通知/不能保证继续 | 中 | 明示「仅在应用保持运行时继续」；journal + 启动恢复 `Interrupted`；导出成功前不转正；重试从头开始；P1 才评估 WorkManager/FGS | t7/t8/t9 设备 |
| R6 | `cross-platform-transfer` 在 API 36.1 实际解析（AOSP 快照无分支）；`device-transfer` 与旧文档冲突 | 中 | 以 `allowBackup=false` 为主防线；保留三段全排除；门禁解析源文件与产物；`[DEVICE]` Android 16 QPR2/17 备份/迁移实测仍必要 | t9/设备 |
| R7 | AndroidX 可能注入 `${applicationId}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION`（签名级，未核实来源库） | 低 | 门禁默认零权限；如出现，只允许该自签名条目并在报告列明来源库/版本；不得出现任何 `android.permission.*` | t5/t9 静态 |
| R8 | `OutOfMemoryError` 捕获/回收后的状态一致性；非 OOM 的 `IOException` 归因 `STORAGE_FULL` 可能误判 | 中 | 单档不重试、每次重试重置输出与 LRU；ENOSPC 仅可识别时归存储不足否则保存失败；JVM 状态机测试穷举转移；`[DEVICE]` OOM 注入/小堆 | t7/t9 |
| R9 | SAF 文档提供方差异（部分提供方不支持 `deleteDocument`、重命名、复制中断） | 中 | 尽力删除并记录短码；取消/失败不报成功；`[DEVICE]` 用本地存储与云盘提供方分别验证 | t7/t9 设备 |
| R10 | Coil 的默认磁盘缓存位置/休眠网络类是否进入 release；仅本地 File 加载的正确性 | 中 | 显式 `diskCache { directory = cacheDir/image_cache }`；依赖门禁查 `releaseRuntimeClasspath` 无 `coil-network-*`/OkHttp；源码不创建 `ImageLoader` 网络组件；`[DEVICE]` 断网加载验证 | t5/t8/t9 |
| R11 | 1000 张列表/瓦片滚动性能与内存抖动未实测 | 中 | Lazy 虚拟化、桶缓存、`trim` 联动、解码并发 2；`[DEVICE]` 帧率/内存曲线/长时间滚动测试 | t8/t7/t9 |
| R12 | targetSdk 37 大屏（sw≥600dp）忽略方向/尺寸限制；旋转/分屏/字体缩放/深色模式 | 中 | 响应式布局、状态在协调器/ViewModel；`[DEVICE]` A12–A14 多配置测试 | t8/t9 |
| R13 | Android 17 app memory limits（`REASON_MEMORY_LIMITER`）/memory budgets API 37.2 阈值未核实；本机无 Android 17 设备 | 低-中 | MVP 不依赖该特性；测试命令记录在 t1；`[DEVICE]` 未来验证；P1 评估 budgets DSL | t9/设备 |
| R14 | 竞品/开源项目参考的许可证（Metapixel、PhotoCollage、PhotoMosaicMagic 未核实；phomo MIT、MagicPuzzle MIT、MixUp Apache-2.0 据 README） | 低 | 不复用其代码/素材；只参考交互概念；若后续借用须先核 LICENSE | 全员 |
| R15 | 版本漂移（实现期出现更新稳定版）、官方文档日期/示例变化 | 低-中 | 版本目录锁定 + 依赖验证元数据（可后补）；更新走 ADR/契约变更；复核发布说明 | t5/t9/队长 |
| R16 | API 28 仅 SAF 的路径与 `CreateDocument` 行为；旧设备性能 | 低-中 | D11 已隔离；`[DEVICE]` API 28/29/33/37 矩阵；无权限声明可静态证明 | t8/t9 设备 |
| R17 | Photo Picker 文档称 5000 个持久授权（实现未定位）与 SAF 512 上限的差异 | 低 | 两者都不依赖：我们不持久化 URI；仅在报告中记录，避免引用为设计依据 | 文档 |
| R18 | 无设备环境无法验证的条目被误当作「已通过」 | 高（流程） | 验收标准逐条标注 `[JVM]/[STATIC]/[BUILD]/[DEVICE]`；t9 报告必须分列三类结果；DEVICE 未跑即写「未验证」，不得写通过 | t9/评审 |

## 11. 溯源矩阵（调研 → 需求/ADR → 验收 → 实现 owner）

| 来源 | 进入需求 | ADR | 验收示例 | owner |
|---|---|---|---|---|
| t1 §2 导入、§3 格式 | FR-IMP-01…12、FR-LOC | ADR-002/008 | AC-F02–F05、AC-F18、AC-D01–D03、AC-D07、AC-D12 | t6/t8/t9 |
| t1 §4/§5 内存/流水线 | NFR-02、FR-PREV-01…03、FR-EXP-01…10 | ADR-004/005/006 | AC-P01/P02/P04/P06、AC-F11/F14/F16、AC-D05/D12 | t7/t9 |
| t1 §6 并发/取消/WorkManager | FR-EXP-04/06/07、FR-REL-01…03、NFR-03 | ADR-006 | AC-F06/F12–F15、AC-D10、AC-P03/P04 | t7/t8/t9 |
| t2 C1–C7、XML、清单 | FR-LOC-01/02、FR-EXP、NFR-01 | ADR-003/007/012 | AC-H02–H07、AC-D01/D04–D06/D08/D09/D11/D13 | t5/t9 |
| t2 导入模型/数据载体/生命周期 | FR-IMP、FR-PROJ、FR-LOC | ADR-002/007/008 | AC-F01/F04/F05/F17/F18、AC-D03/D08 | t6/t9 |
| t3 P0/状态机/降级契约 | FR-MOS/WALL/PREV/EXP/REL | ADR-005/006/009 | AC-F06–F10/F15/F16、AC-D09–D12、AC-H06 | t8/t7/t9 |
| 队长 D1/探针 | FR-IMP-02、NFR-01、H1/H8 | ADR-001/011 | AC-H01/H08/H09、AC-F07、AC-D12 | t5/t9 |

（完整逐条映射见 [验收标准](acceptance-criteria.md) §6；验收编号为 AC-H/AC-F/AC-P/AC-D。）

## 12. 未决事项与后续工作

1. **t5 骨架**：按[工程契约](engineering-contract.md) §1/§2/§4/§12 落盘 Gradle 工程、Manifest、三份 XML、`contract/`、`AppContainer` 与占位实现；交付物必须本机 `assembleDebug` + `testDebugUnitTest` + `lintDebug` 通过，并在 `docs/work/photomosaic/implementation-notes.md` 记录实际插件 DSL 与探针差异。
2. **t6 数据/导入**：Room schema v1 导出并提交；`DefaultImportCoordinator`/`FileWorkingCopyStore`/仓库/设置实现 + 单测（配额、重复、超配额、取消、失败隔离、孤儿清理、启动恢复）。
3. **t7 引擎/渲染/导出**：纯引擎与单测（网格全 P 快照、Lab/ΔE76 基准、贪心确定性、裁剪、预算）；`DefaultGenerationCoordinator`、`DefaultPreviewTileProvider`、`DefaultExportCoordinator`（预检、逐档 OOM、journal、恢复、取消）。
4. **t8 UI**：项目库/创建/编辑器预览/素材池/导出面板/成功页；旧结果状态、进度、真实档位、错误分类与动作、降级契约文案；不承诺后台完成。
5. **t9 验证**：`verification/photomosaic_gates.py`（静态：权限/XML/依赖/源码/版本/纯 Kotlin import/契约常量）；验收 `acceptance/` JVM 测试；构建与 lint；如条件允许再在真机执行 `[DEVICE]` 项并出报告。**未执行的设备项不得标记通过。**
6. **独立评审**：由非实现者按验收标准与契约评审；t4 作者不评审自己的代码；发现需要修改契约时报队长走变更控制。
7. **P1/后续**：断点续导（需重新评估零权限后台方案与 WorkManager/FGS 条件）、PNG/WebP、素材重复使用次数、点格看原图、照片墙拖拽/单格取景、撤销重做、memory budgets API 37.2、基线剖面/真机性能仪表化、Play Data Safety 表单与正式签名发布（密钥仅环境/未跟踪文件）。

## 13. 公共来源

以下链接为调研中实际使用的官方/公开入口（抓取/查阅日期 2027-01-02；竞品信息为其公开页面/README，属厂商或作者自述，未独立实测）。

**Android 平台与构建（developer.android.com）**
- [AGP 9.5.0 发布说明](https://developer.android.com/build/releases/agp-9-5-0-release-notes)｜[Gradle 插件发布与兼容矩阵](https://developer.android.com/build/releases/gradle-plugin)
- [Compose BOM 版本映射](https://developer.android.com/develop/ui/compose/bom/bom-mapping)｜[Compose 图形绘制概览](https://developer.android.com/develop/ui/compose/graphics/draw/overview)
- [Android 17 行为变更（全部应用）](https://developer.android.com/about/versions/17/behavior-changes-all)｜[Android 17 行为变更（targetSdk 37）](https://developer.android.com/about/versions/17/behavior-changes-17)｜[Android 12 行为变更](https://developer.android.com/about/versions/12/behavior-changes-12)｜[Android 12 兼容性框架变更](https://developer.android.com/about/versions/12/reference/compat-framework-changes)
- [Kotlin GitHub Releases](https://github.com/JetBrains/kotlin/releases)｜[kotlinx.coroutines GitHub Releases](https://github.com/Kotlin/kotlinx.coroutines/releases)

**媒体、导入、渲染、内存**
- [Photo Picker 概览](https://developer.android.com/training/data-storage/shared/photo-picker)｜[Photo Picker 标准集成](https://developer.android.com/training/data-storage/shared/photo-picker/standard)｜[嵌入式 Photo Picker](https://developer.android.com/training/data-storage/shared/photo-picker/embedded)｜[androidx.photopicker 发布](https://developer.android.com/jetpack/androidx/releases/photopicker)
- [MediaStore 参考](https://developer.android.com/reference/android/provider/MediaStore)｜[`getPickImagesMaxLimit()`](https://developer.android.com/reference/android/provider/MediaStore#getPickImagesMaxLimit())｜[MediaStore 访问共享媒体](https://developer.android.com/training/data-storage/shared/media)
- [支持的媒体格式](https://developer.android.com/media/platform/supported-formats)｜[ImageDecoder 参考](https://developer.android.com/reference/android/graphics/ImageDecoder)｜[BitmapRegionDecoder 参考](https://developer.android.com/reference/android/graphics/BitmapRegionDecoder)
- [高效加载大位图](https://developer.android.com/topic/performance/graphics/load-bitmap)｜[位图内存管理](https://developer.android.com/topic/performance/memory/bitmaps)｜[位图内存指南](https://developer.android.com/topic/performance/memory/guide/bitmaps)｜[内存预算（API 37.2）](https://developer.android.com/topic/performance/memory/budgets)
- [WorkManager 发布说明](https://developer.android.com/jetpack/androidx/releases/work)｜[WorkManager 入门](https://developer.android.com/topic/libraries/architecture/workmanager/getting-started)｜[长时运行 Worker](https://developer.android.com/develop/background-work/background-tasks/persistent/how-to/long-running)｜[ListenableWorker 参考](https://developer.android.com/reference/androidx/work/ListenableWorker)

**隐私、存储、备份、发布**
- [应用清单 `<application>`](https://developer.android.com/guide/topics/manifest/application-element)｜[Auto Backup](https://developer.android.com/identity/data/autobackup)｜[DataStore](https://developer.android.com/topic/libraries/architecture/datastore)｜[Room](https://developer.android.com/training/data-storage/room)｜[SAF 文档](https://developer.android.com/training/data-storage/shared/documents-files)｜[Network Security Configuration](https://developer.android.com/privacy-and-security/security-config)｜[Manifest.permission#INTERNET](https://developer.android.com/reference/android/Manifest.permission#INTERNET)
- [Google Play Data safety](https://support.google.com/googleplay/android-developer/answer/10787469?hl=en)｜[Play 用户数据与权限政策](https://support.google.com/googleplay/android-developer/answer/9842756?hl=en)｜[Play 受限权限（照片与视频）](https://support.google.com/googleplay/android-developer/answer/14115180?hl=en)｜[应用签名](https://developer.android.com/studio/publish/app-signing)
- AOSP 源码（经 t2 查阅）：`frameworks/base/services/core/java/com/android/server/uri/UriGrantsManagerService.java`、`services/backup/java/com/android/server/backup/fullbackup/FullBackup.java`、`services/backup/java/com/android/server/backup/params/BackupParams.java` 及 `BackupAgent`/`BackupUtils`、`MediaStore`/`MediaProvider`；具体行号与快照说明见 t2 文档 §8。
- 版本元数据：Google Maven（`dl.google.com/dl/android/maven2/` 各 artifact `maven-metadata.xml`）与 Maven Central（`repo1.maven.org/maven2/`）查询于 2027-01-02；Coil 3.7.0、Room 2.8.5、KSP 2.3.16 依赖元数据见 t2 §6.1。

**竞品与参考产品（t3 文档 §2 有逐项分析；以下为公开页面）**
- [PicCollage 拼贴](https://piccollage.com/create)｜[Picsart 拼贴制作](https://picsart.com/collage-maker/)｜[Google 相册拼贴帮助](https://support.google.com/photos/answer/12637115?hl=en)｜[Easybrain Jigsaw Puzzles](https://easybrain.com/jigsawpuzzles)
- [Imagia 照片马赛克](https://imagiastore.com/photo-mosaic-app)｜[PhotoMosaicCreator](https://photomosaiccreator.com/app)｜[AndreaMosaic FAQ](https://www.andreaplanet.com/andreamosaic/faq/)｜[TurboMosaic 版本对比](https://www.turbomosaic.com/compare-editions.html)
- 开源：[phomo](https://github.com/loiccoyle/phomo/)｜[Metapixel](https://www.complang.tuwien.ac.at/schani/metapixel/)｜[PhotoCollage](https://github.com/gusbauer/PhotoCollage)｜[MagicPuzzle](https://github.com/mjnhmd/MagicPuzzle)｜[MixUp](https://github.com/GerardBradshaw/MixUp)｜[PhotoMosaicMagic](https://github.com/donfuxx/PhotoMosaicMagic)
- 说明：开源项目许可证仅在 README 层面记录（phomo MIT、MagicPuzzle MIT、MixUp Apache-2.0；其余未核实），不复用其代码与素材。

**本任务离线校验记录（t4 执行）**
- 从 [工程契约](engineering-contract.md) 提取 4 段 XML 用 Python `xml.etree.ElementTree` 解析：`manifest`、`full-backup-content`、`data-extraction-rules`、`network-security-config` 全部通过。
- 用 Python 参考实现核对契约 §4.7 输出尺寸表与 §5.2 网格示例（P=999/3/4，四画幅 × 三密度），结果与文档一致；生成公式的全范围（P=3..999）快照由 t7 单测锁定。
- 构建/单测/设备均未在 t4 执行；本机可构建性依据队长探针日志（`tmp/acp-probe/build.log`、`room-build.log`，gitignored）。
