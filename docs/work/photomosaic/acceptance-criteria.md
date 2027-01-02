# 可量化验收标准 v1.0（冻结）

- 日期：2027-01-02；状态：**t4 冻结**。本文件是 t9 质量验证、队长发布裁决与后续独立评审的唯一验收口径。
- 验证方式标签：
  - `[JVM]`：纯 Kotlin/JUnit 单测，无 Android 依赖，本机 `testDebugUnitTest` 可跑 → **必须通过（阻断）**；
  - `[STATIC]`：构建产物/依赖图/XML/源码扫描，本机可跑 → **必须通过（阻断）**；
  - `[BUILD]`：`assembleDebug`/`lintDebug` 本机可跑 → **必须通过（阻断）**；
  - `[DEVICE]`：需模拟器/真机、Android 运行时、系统相册/媒体提供方、Android 17 memory limiter → **本机当前无法执行，必须如实标「未执行」**；公开发布前必须补测并留证。
- 阈值分「硬门禁」与「初始目标（首轮真机基准后由队长校准，校准需记录证据）」。内存上界、零权限、无假成功、1000 配额为硬门禁，不可用速度理由放宽。
- 当前状态：t4 只完成口径冻结；未构建应用、未运行下列任何测试。t9 执行后逐项填写「实测/证据/日期」，「未执行」不得记为通过。

## 1. 硬约束门禁（H）

| ID | 验收项 | 方法 | 通过阈值 | 方式 |
|---|---|---|---|---|
| AC-H01 | 1000 总配额与计数 | 对 `ImportPlanner`/`QuotaPolicy` 纯逻辑与仓储规约跑单测 | 已有 999 接受 1 张→1000；第 1001 张被拒且 `overQuotaCount` 正确；重复不占额；主图计入；主图马赛克候选 `P = V−1`；照片墙 ≤1000；任意序列后 `N ≤ 1000` | [JVM] |
| AC-H02 | release 零权限、零联网能力 | `aapt2 dump permissions <release-apk>` + 合并清单扫描；模拟真实 release 变体 | 不出现 `android.permission.INTERNET`、`ACCESS_NETWORK_STATE`、`CHANGE_NETWORK_STATE`、`ACCESS_WIFI_STATE`、`AD_ID`、`READ_MEDIA_*`、`READ/WRITE_EXTERNAL_STORAGE`、`MANAGE_EXTERNAL_STORAGE`、`ACCESS_MEDIA_LOCATION`、`POST_NOTIFICATIONS`、`WAKE_LOCK`、`FOREGROUND_SERVICE*`；除人工 allowlist 的自签名 `protectionLevel=signature` 权限外无任何 `<uses-permission>`；allowlist 为空或仅记录来源 | [STATIC]+[DEVICE] |
| AC-H03 | 备份/迁移三段排除 | Python ElementTree 解析源码 XML + `aapt2 dump xmltree` 产物资源 + 合并清单属性检查（t2 B1–B3） | `data_extraction_rules.xml` 根 `data-extraction-rules`，恰有 `cloud-backup`、`device-transfer`、`cross-platform-transfer`（`platform="ios"`）三段；每段恰 9 个 `exclude`（root/file/database/sharedpref/external/device_root/device_file/device_database/device_sharedpref，`path="."`）；全文 0 个 `include`、0 个 `device-to-device`；`backup_rules.xml` 根 `full-backup-content` 9 exclude 0 include；清单 `allowBackup=false`、`hasFragileUserData=false`、`fullBackupContent=@xml/backup_rules`、`dataExtractionRules=@xml/data_extraction_rules`、`debuggable` 缺省/false、无 `backupAgent`，`usesCleartextTraffic=false`、`networkSecurityConfig=@xml/network_security_config` | [STATIC] |
| AC-H04 | 依赖白名单与禁入家族 | `./gradlew :app:dependencies --configuration releaseRuntimeClasspath` 导出后按 group/artifact 黑名单匹配（t2 C1/C2） | 与工程契约 §2.2 白名单一致；0 命中：`androidx.work`、`io.coil-kt.coil3:coil-network-*`、`okhttp`、`retrofit`、`ktor-client`、`volley`、`cronet`、`com.google.firebase`、`com.google.android.gms`、`play-services`、`sentry`、`datadog`、`mixpanel`、`amplitude`、`segment`、`appsflyer`、`adjust`、`admob`、`conscrypt`、`security-crypto`、junit/robolectric/leakcanary（release）；版本目录无 `+`/`SNAPSHOT` | [STATIC] |
| AC-H05 | 源码无网络/遥测/动态加载/敏感日志 | 对 `app/src/main` grep：`HttpURLConnection`、`okhttp`、`WebView`、`loadUrl`、`Socket(`、`InetAddress`、`DownloadManager`、`Firebase`、`Sentry`、`DexClassLoader`、`PathClassLoader`、`Runtime.getRuntime().exec`、`System.load`、`Log.d`/`Log.v` 敏感参数 | 上述入口 0 命中；release 不输出 URI/路径/文件名/像素/EXIF 日志 | [STATIC] |
| AC-H06 | 文案边界与隐私披露 | 审查 `strings.xml`/隐私说明 | 含「不申请联网权限、无私钥/无遥测、私有数据不参与备份迁移、仅主动导出才写出副本」准确表述；含系统选择器云来源与导出后相册/云同步提示；无「绝对不泄露/取证读不到/原始分辨率/无损/印刷级」等未证实承诺 | 人工审查 |
| AC-H07 | 版本可追溯 | 核对 `libs.versions.toml` 与综合报告 §5 | 每个版本有发布日期或官方页面/元数据依据 + 已核实/未核实标注；无预发布版进入 release；无已弃用 API 使用（`BitmapFactory` 两遍解码、`RenderScript`、`isShareable`、`getExternalFilesDir` 写工作数据、`MODE_WORLD_READABLE` 等 0 命中） | [STATIC] |
| AC-H08 | 构建、单测、lint 本机通过 | 在仓库根 `source tmp/android-toolchain/env.sh` 后执行 `cd photomosaic && gradle :app:assembleDebug :app:testDebugUnitTest :app:lintDebug`（或 wrapper 等价命令） | 三条任务成功；lint 0 error（warning 有清单说明）；Debug APK 生成；测试报告 0 failed、0 skipped（有跳过须逐条说明） | [BUILD] |
| AC-H09 | 本机无设备可验证架构 | 检查 `engine/` 包 import 与测试执行 | `engine/` 无 `android.*`/`androidx.*` import（可用脚本检查）；所有 [JVM] 用例在无模拟器环境通过 | [STATIC]+[JVM] |

## 2. 功能验收（F）

| ID | 验收项 | 方法 | 通过阈值 | 方式 |
|---|---|---|---|---|
| AC-F01 | 项目生命周期与自动保存 | 仓储/状态规约测试（假存储）+ 设备走查 | 新建两模式默认值正确；重命名/更新设置持久；删除项目后项目、照片行、工作副本、缩略图缓存均不可见；原图与导出件不存在被删除路径；`deleteAllLocalData` 清空全部表/工作目录/缓存/设置 | [JVM]+[DEVICE] |
| AC-F02 | 单批上限策略 | `ImportPlanner.nextBatchLimit` 单测（注入平台上限 100/200/24/1） | `= max(1, min(remaining, platformMax))`；remaining=0 时不发起；平台上限来自查询（API 33+），低版本回退常量 100 并记录 `[未核实]` | [JVM]+[DEVICE] |
| AC-F03 | 导入计数、超限、重复、失败、取消 | `ImportPlanner` 纯逻辑 + `DefaultImportCoordinator` 假解码/假存储规约测试 | 见综合边界：空列表→0；重复 k→`duplicateCount=k` 不占额；剩余 5 收到 8 新→接受 5、`overQuotaCount=3`；剩余 0→全部计入 overQuota、不建行；单张失败→`failedCount+1`、不在 N/V、其余继续；取消→已 READY 保留、未处理 `cancelledRemaining` 行删除、无 `IMPORTING` 残留；`accepted = ready + cancelled + failed`；N 始终 ≤1000 | [JVM] |
| AC-F04 | 工作副本规范 | 常量与命名单测；真机/仪器解码样本（EXIF 3/6/8、透明 PNG、HEIF 可选、动图首帧、损坏、超大） | 常量 = 2048 px / q90 / 并行 2 / 源像素上限 100,000,000；路径恰为 `noBackupFilesDir/working/<projectId>/<photoId>.jpg`；成功后宽高=方向校正尺寸且 ≤2048；JPEG 可解、无 EXIF/GPS；透明区域为白底；失败项无残留 `.part/.jpg` | [JVM]（常量/路径）+[DEVICE]（解码） |
| AC-F05 | 素材移除、主图替换、不可用 | 规约测试 + 设备走查 | 批量移除 k 后 N 减 k、文件删除；移除主图后 `mosaicMainPhotoId=null` 且状态 `Failed(MainMissing)`；替换主图为池内旧图 N 不变、新图占额并重校验 1000；工作副本损坏→`UNAVAILABLE` 计数 k；`removeUnavailable` 清理；重试校验恢复/仍失败行为正确 | [JVM]+[DEVICE] |
| AC-F06 | 生成状态机 | 用可控调度器的 `GenerationCoordinator` 测试：连发参数变更、取消、失败、完成乱序 | 参数变化后≤防抖窗口进入 `Generating(previous)`；连续 10 次变更只产生 1 次最终 `Ready`，旧代结果不覆盖；取消→`Stale(previous)` 或 `Idle`；失败保留 `previousPlan`；`Ready.plan.layoutHash == 当前输入指纹对应值`；无 `previous` 时 `Generating(null)` | [JVM] |
| AC-F07 | 主图马赛克网格边界 | `MosaicGridPlanner` 穷举 P=3..999 × 4 画幅 × 3 密度 | `1 ≤ c·r ≤ G_target`；`0.5 ≤ (a·r/c) ≤ 2.0`（G_target=1 时 1×1）；每档取最大合法格数；默认满密度；`P=3` 合法；`P=999,a=1,满` → 37×27=999；同输入结果恒定；显示用 `cols×rows·使用G/候选P` 数值与 plan 一致 | [JVM] |
| AC-F08 | 照片墙网格几何不变量 | `WallGridPlanner` 穷举 V∈{1,2,3,4,5,7,8,31,32,33,100,999,1000} × 4 画幅 × 3 间距 | 所有照片恰出现 1 次；每行格等高、行内等宽、行数 = `clamp(round(sqrt(V/a)),1,V)`、各行照片数 ∈ {q,q+1}、总行数 r；无空洞（union 覆盖可用区域）、无重叠（两两交集面积=0）、无拉伸（`srcCrop` 宽高比 = 目标格宽高比，误差<1e-5）；间距=0 时候选覆盖 100% 画布；外边距=内间距；随机种子相同→顺序相同、不同种子可不同 | [JVM] |
| AC-F09 | 颜色与匹配正确性 | `ColorMath` 标准向量测试 + `MosaicMatcher` 性质测试 | 已知 sRGB 向量→Lab 与标准参考值误差 <1e-3；ΔE76 对称、非负、同色为 0；每格恰 1 个素材、每素材至多用 1 次、G 格全部指派；相同输入两次运行结果逐项相同；打乱输入照片顺序但保持候选顺序集合时，对同一 `(cell,photo)` 配对结果确定（按候选顺序作为 tie-break）；贪心对人工构造小样例命中预期指派 | [JVM] |
| AC-F10 | 裁剪与焦点 | `CropMath` 单测 | 主图 cover 焦点 (0,0)/(0.5,0.5)/(1,1) 裁剪框在源内、比例=画幅、面积最小充分；墙/瓦片 cover 居中比例正确；横竖混合无误 | [JVM] |
| AC-F11 | 导出档位与像素尺寸 | `ExportTierPolicy` 表驱动测试 | memoryClass/maxHeap 组合：256/256+非低内存→[4096,3072,2048]；192→[3072,2048]；128→[2048]；低内存标记→[2048]；默认取首项；尺寸表：4096→4096²、3277×4096、3072×4096、4096×2304；3072→3072²、2458×3072、2304×3072、3072×1728；2048→2048²、1638×2048、1536×2048、2048×1152 | [JVM] |
| AC-F12 | 导出预检与素材缺失 | 假素材存储/假渲染器 + `DefaultExportCoordinator` | 计划含不存在/UNAVAILABLE/文件缺失的 photoId → 立即 `Failed(MATERIAL_UNAVAILABLE)`，`affectedPhotoIds` 准确，发布器调用次数 0，无临时文件/ pending 行；成功路径中单格解码失败→同样失败并清理，绝不产出含占位格的“成功”文件 | [JVM]+[DEVICE] |
| AC-F13 | 取消与收尾 | 假渲染器（每格延迟可控）+ 真机走查 | 提交门前取消后不再开始新解码；状态进入 `Cancelled`，不进入 `Succeeded`；仅清理本 run 的临时 `.part/.jpg`、输出位图引用与 `active-<runId>.json`；已插入的 pending 行按 SAF/MediaStore 分派删除；可立即再次 `startExport` 成功且旧 run 延迟清理与重启互不污染；Gallery `IS_PENDING=0` 转正前与 SAF 复制完成返回前的提交门若判定取消已胜出则绝不发布并删除待发布目标，若提交已胜出且成品可见则诚实进入 `Succeeded` 而不发 `Cancelled`；真机记录收尾耗时（目标：≤ 1 个在途解码 + 1 格绘制时间，记录实测 ms） | [JVM]+[DEVICE] |
| AC-F14 | 内存不足自动降档 | 假渲染器在第 1/2/3 档抛 `OutOfMemoryError` | 依次尝试可用档位更低档，成功后 `ExportSuccess.autoDowngraded=true`、`requestedTier≠actualTier`、尺寸/字节与最终档一致；最低档仍 OOM → `Failed(OUT_OF_MEMORY)`；每档只尝试一次；过程中无临时残留 | [JVM]+[DEVICE] |
| AC-F15 | 导出日志与中断恢复 | 假临时目录 + 假 pending 删除器 + 构造多个 `active-<runId>.json`/旧 `active.json`/`.part`/`.jpg` | 正常完成/取消/失败后仅本 run 的 journal 与临时文件清空；模拟进程死亡遗留多个 run（含 phase=RENDER 与 SAVING+pendingUri，SAF 与 MediaStore 两类）→ 重建协调器后联合扫描并合并恢复，状态 `Interrupted(最新 journal.projectId)`，全部临时文件与 journal 删除、SAF pending 走 `DocumentsContract.deleteDocument`、MediaStore pending 走 `resolver.delete`，各收到准确 URI、`acknowledgeTerminal()` 后 `Idle`；不自动发布任何文件 | [JVM]+[DEVICE] |
| AC-F16 | 预览与导出一致 | 对同一 `RenderPlan` 断言预览请求的 `(photoId,dst,srcCrop)` 序列与导出绘制序列完全相同；设备上导出与预览缩略视觉/结构比对 | 两者消费同一 `RenderPlan` 实例/字段；渲染器不含布局逻辑；设备验收：同参数下缩略预览与导出缩略图的结构、裁剪、方向、背景、间距一致（允许分辨率/压缩差） | [JVM]+[DEVICE] |
| AC-F17 | 删除与孤儿清理 | 假文件系统 + 真机走查 | `working/` 中无 DB 行的项目目录/照片文件在 `recoverOnStartup` 后被删除；有 DB 行的 READY 文件保留；`export-tmp` 由导出恢复清理；删除失败后下次启动补删 | [JVM]+[DEVICE] |
| AC-F18 | 导入启动恢复 | 构造 `IMPORTING` 行 + 半成品文件 | 启动后 `IMPORTING` 行删除、其 `.part/.jpg` 删除、N 扣除；`READY`/`UNAVAILABLE` 不受影响；无异常抛出 | [JVM]+[DEVICE] |

## 3. 性能与内存（P）

| ID | 验收项 | 方法 | 阈值 | 方式 |
|---|---|---|---|---|
| AC-P01 | L2 缓存预算公式 | `CacheBudget` 纯函数单测 | `official = stateMultiplier × min(2×w×h×4, 0.20×memoryClassBytes)`；`budget = min(official×0.75, 32 MiB)`；1080×2400、256 MiB、前台 → official≈19.8 MiB、budget≈14.85 MiB；`onTrimMemory(RUNNING_LOW)` 后乘 0.5 并驱逐到预算内；缓存字节统计 ≤ budget；1000 张需求只驻留可见+预取（测试中请求 1000 张后条目数 ≤ 预算允许值） | [JVM] |
| AC-P02 | L3 导出 LRU 上限 | `ByteLruCache` 单测 | 容量封顶 12 MiB 且最多 16 项；插入超限即淘汰最旧；`clear()` 后为 0；不缓存软件全尺寸原图 | [JVM] |
| AC-P03 | 端到端性能基线（初始目标，待实测校准） | 参考中端机 + 低端机，1000 张本地 12MP JPEG（另含 48MP/HEIF 小比例混合），记录机型/SoC/RAM/Android 版本/并行度/档位/峰值内存 | 首屏可交互 ≤1.5 s；满密度生成 p95 ≤8 s（中端）；导出 4096² 中端 p95 ≤60 s、低端 ≤180 s 且不触发中断；1000 张导入中端 p95 ≤300 s、低端 ≤600 s；进度持续更新、无 ANR。**首轮实测后由队长校准并记录**；未校准前不得宣称达成 | [DEVICE] |
| AC-P04 | 导出内存峰值与降级（硬） | 中端/低端机 4096² 导出期间 `adb shell dumpsys meminfo <pkg>` 连续采样 + Android Studio Profiler；API 37.2 上 `adb shell am memory-limiter manual <pid> <MB>|max|none` 加压 | 4096² 增量峰值目标 ≤约 110 MiB（`[推断]`，实测校准）；任何档位不 OOM、不出现 `REASON_MEMORY_LIMITER` 退出；低内存设备默认只提供安全档；人为收紧限额时自动降档成功并报告实际档位；临时缓冲量级被记录 | [DEVICE] |
| AC-P05 | 1000 格预览与滚动流畅 | 真机 1000 张混合尺寸滚动素材池 + 全览/放大/复位预览，Perfetto/FrameTiming 采样 | 无 OOM/ANR；不常驻 1000 张硬件位图（内存样本/缓存条目断言）；缓存遵守 AC-P01；丢帧与首屏时间记录并达校准目标 | [DEVICE] |
| AC-P06 | 编码耗时/临时内存 | 对 4096² 三画幅编码计时与内存采样 | 记录 JPEG q92 编码耗时与额外临时内存，作为 AC-P04 的校准输入；不得超安全档内存上界 | [DEVICE] |

## 4. 隐私、生命周期与兼容性（D，设备/产物）

| ID | 验收项 | 方法 | 通过阈值 | 方式 |
|---|---|---|---|---|
| AC-D01 | 零权限选图到 1000（t2 D1） | 模拟器/真机 API 28/29/30/33/35/36/37 代表矩阵：首次打开无权限弹窗；分批选至 1000 | 系统不弹本应用权限请求；`dumpsys package` requested permissions 为空或仅 allowlist 自签名；N=1000；第 1001 张被拒并提示；重复/取消不丢已选 | [DEVICE] |
| AC-D02 | 平台单批上限与回退（t1 A1/A2、t2 D2） | 真机读取 `getPickImagesMaxLimit()`；mock 100/200；API 28/29 无 backport 环境强制回退 | 请求数=min(剩余, 上限)；回退返回超量时应用层截断且提示；API 28–32 回退常量 100 不导致异常；不硬编码 API 33+ 上限 | [DEVICE] |
| AC-D03 | 项目不依赖来源 URI（t2 D3） | 导入 1000 张后强停/重启；移走/删除原图再打开项目 | 重启后全部 1000 张预览可用；删除原图不影响项目；持久 URI 授权数为 0（从不 take）；卸载重装后项目为空 | [DEVICE] |
| AC-D04 | 备份与迁移实测（t2 B5/B6/D7） | 可备份模拟器/设备 `bmgr backupnow`、`dumpsys backup`、D2D 迁移预览/日志；API 36.1+ 检查 `cross-platform-transfer` 解析 | 无任何应用私有文件（DB/DataStore/工作副本/缓存）进入 cloud/D2D/cross-platform 集合；`<device-transfer>` 被解析（`<device-to-device>` 必失败）；跨平台 section 若被证实无效则移除并更新 ADR/测试；厂商差异记录 | [DEVICE] |
| AC-D05 | 双通道导出与 pending（t1 A8、t2 D5） | API 29+ MediaStore 导出、失败注入、取消；SAF 导出到用户位置、取消；API 28 仅 SAF | 写入中 `IS_PENDING=1` 对外不可见；成功后可被相册打开、MIME/扩展名/尺寸正确；失败/取消后无 pending 行、无半成品、无残留文件；API 28 无存储权限弹窗且仅 SAF；文件名不含源文件名、不覆盖旧文件 | [DEVICE] |
| AC-D06 | 导出无位置隐私（t2 D6） | 含 GPS EXIF 的测试图导入并导出；`ExifInterface`/`exiftool` 检查；抓应用日志 | 导出文件无 GPS/作者/源路径/源文件名标签；应用日志无 URI/路径/文件名/EXIF；源图未被修改 | [DEVICE]+[STATIC] |
| AC-D07 | 导入取消/磁盘满/损坏（t1 A9、t2 D4） | 导入中取消、杀进程、磁盘满、损坏/不支持/无 HEIF 设备选入 HEIF | 无半成品/孤儿；失败逐张汇总；其余可用；不崩溃；占位明确 | [DEVICE] |
| AC-D08 | 删除、卸载、清缓存（t2 D8） | 删除项目、删除全部本地数据、清缓存、卸载重装 | 私有目录/DB/缓存按预期清空；导出件保留并提示自行管理；无残留孤儿；源图不动 | [DEVICE] |
| AC-D09 | 大屏/旋转/分屏/深色/字体缩放（t1 A13/A14） | sw≥600dp 模拟器/平板/折叠屏横竖屏、分屏、深色、字体放大、不同 density | 布局重排无裁切/重叠；预览重绘无花屏/拉伸；编辑与进行中导出不因旋转丢状态或重启任务；导出不受主题影响；按钮有中文标签/无障碍描述 | [DEVICE] |
| AC-D10 | 导出前后台与进程死亡（t1 A12，按 ADR-006 修订） | 导出中 Home 键、切应用、`adb shell am kill`、强制停止后重开 | 进程存活时后台继续或暂停后回前台仍在运行/完成；进程被杀后无半成品被发布；重开显示「上次导出被中断，未完成」；项目草稿完好；重新导出成功。**不再要求 WorkManager 重调度或通知保证** | [DEVICE] |
| AC-D11 | 飞行模式全流程（t1 A16） | 飞行模式完成导入（本地原图）、编辑、预览、导出；云来源条目离线场景 | 全流程成功；应用无网络权限/调用；云来源不可读时显示不可用并说明由系统取回 | [DEVICE] |
| AC-D12 | 预览/导出内容一致性（t1 A7） | 多模板（两模式×四画幅×密度/间距/背景）+ EXIF 3/6/8、透明 PNG、横竖混合、重复源、1000 格 | 输出尺寸=策略尺寸；每格对应正确、方向正确、cover 裁剪正确、无错位/漏格/拉伸；同一源多次出现正确；缩略图/导出结构一致；透明源白底合成 | [DEVICE] |
| AC-D13 | 签名与发布卫生（t2 A4–A6、C7） | `apksigner verify --verbose --print-certs`；`git ls-files` 检查 keystore/属性 | release 由非 debug 上传密钥签名且验证通过；无调试/测试组件；秘密不入库；Data safety 表单与文案一致（发布前） | [STATIC]+发布流程 |

## 5. 设备与兼容矩阵（t9 执行范围）

| 维度 | 取值 |
|---|---|
| API | 28（Android 9，SAF-only 导出、无 picker 回退）、29、30、31、33（运行时 picker 上限）、35、36.1（cross-platform-transfer）、37.2（memory limiter、targetSdk 37 大屏行为） |
| 形态 | 手机竖/横、sw≥600dp 平板/折叠屏、分屏 |
| 配置 | 深色/浅色、不同 density、字体缩放 |
| 样本 | 1000 张混合（12MP 为主，含 48MP、HEIF/AVIF 可选、EXIF 3/6/8、透明 PNG、损坏、不支持格式、动图首帧）；另备 0/1/2/3/4/5/999/1000 张集合 |
| 内存档 | 低端（memoryClass ≤128 MiB 或低内存标记）、中端 192–256 MiB、高端 ≥384 MiB；`am memory-limiter manual` 加压 |

当前环境无设备/模拟器执行记录：上表 `[DEVICE]` 项全部为**待执行**。

## 6. 追溯矩阵

### 6.1 t1 A1–A16 → 本文件

| t1 | 本文件 | 备注 |
|---|---|---|
| A1 | AC-D01, AC-F02, AC-F03 | 取消/超限/重复语义已细化 |
| A2 | AC-D02, AC-F02 | t1 的 takePersistable 验收被 ADR-002 取代：从不 take；重启仍可读因私有副本 |
| A3 | AC-D03 | 持久授权数应为 0 |
| A4 | AC-P01, AC-P05, AC-D09 | |
| A5 | AC-F04 | `setTargetSize` 输出尺寸断言 |
| A6 | AC-F14, AC-P04 | 4096 增量峰值 ≤110 MiB 为待校准目标；自动降档为硬 |
| A7 | AC-D12, AC-F16 | 导出不含占位格 |
| A8 | AC-D05, AC-F11 | MVP 仅 JPEG；PNG/WebP 移 P1 |
| A9 | AC-F03, AC-F12, AC-D07, AC-F05 | 导出遇损坏/缺失改为失败而非 placeholder+skippedCount（C-04） |
| A10 | AC-F13, AC-F03 | |
| A11 | AC-F13, AC-F14 | 阶段 PREPARING/RENDERING/ENCODING/SAVING |
| A12 | AC-D10, AC-F15 | 按 ADR-006：无 WorkManager；中断如实提示 |
| A13 | AC-D09 | |
| A14 | AC-D09 | |
| A15 | AC-P03, AC-P04 | 初始目标待校准 |
| A16 | AC-D11, AC-H02 | |

### 6.2 t2 门禁 → 本文件

| t2 | 本文件 |
|---|---|
| A1–A6 | AC-H02, AC-H03, AC-H08, AC-D13（aapt2/apksigner 在 release 产物可用时执行；签名项发布前） |
| B1–B4 | AC-H03（源码 XML + 打包资源 + 接线）；B4 备份域逃逸由 AC-F04/ADR-007 路径检查 + 源码扫描（仅 `working/`、`cacheDir/`、Room、DataStore） |
| B5–B6 | AC-D04 |
| C1–C7 | AC-H04, AC-H05, AC-H07, AC-D13 |
| D1–D9 | AC-D01…AC-D11 |

### 6.3 t3 D1–D10 / P0 → 本文件

| t3 | 裁决 | 本文件 |
|---|---|---|
| D1 计数 | 主图计入 1000（队长） | AC-H01, AC-F03, AC-F05 |
| D2 两模式 | 同时交付，马赛克主打 | AC-F07–AC-F10, AC-F04 |
| D3 最低 4 张/替换主图 | 冻结为 V≥4；旧主图回池，新图占额 | AC-F05, AC-F06（InsufficientMaterials/MainMissing） |
| D4 密度/重复 | 满默认；每张至多一次；显示实际网格与使用数 | AC-F07, AC-F09 |
| D5 格式/档位 | JPEG q92；4096/3072/2048；真实 W×H | AC-F11, AC-D05 |
| D6 保真 | 共用 RenderPlan；旧结果不用于新导出 | AC-F06, AC-F16, AC-D12 |
| D7 导入原子/取消/恢复 | DB 占位+私有副本+启动清理；进程作用域导出 | AC-F03, AC-F15, AC-F18, AC-D10 |
| D8 编辑深度 | 墙仅间距/背景/画幅/随机/批量移除；不做撤销栈 | AC-F08, AC-F05 |
| D9 纯本地与云来源 | 应用无网络；云条目不可用→占位说明 | AC-D11, AC-H06 |
| D10 文案命名 | 「主图马赛克」「照片墙拼贴」；隐私声明仅在门禁通过后展示 | AC-H06 |
| P0 本地项目库/自动保存 | | AC-F01, AC-D09 |
| P0 导入与素材池 | | AC-F02–AC-F05, AC-D01–AC-D03 |
| P0 预览 | | AC-F06, AC-F16, AC-P01, AC-P05, AC-D09 |
| P0 导出 | | AC-F11–AC-F16, AC-D05, AC-D06, AC-D10 |
| P0 可靠性与纯本地 | | AC-F15–AC-F18, AC-H02–AC-H06, AC-D07–AC-D11 |

## 7. 判定规则

1. **阻断**：任一 `[JVM]`/`[STATIC]`/`[BUILD]` 门禁失败，或需求 P0 对应的可本机验证项失败 → 不得进入发布候选，下游实现任务不得标记 completed 为「质量通过」。
2. **设备项**：`[DEVICE]` 全部为「未执行」时，可完成本机工程交付与内部验收，但**不得对外宣称已通过真机验收 / 已达成性能目标 / 已证明备份排除**。
3. **校准**：AC-P03 的初始目标可在首轮真机基准后由队长校准（记录机型、样本、原始数据、新阈值）；AC-P04/AC-P01 的内存上界只可收紧，放宽须新 ADR 与证据。
4. **证据**：每个通过项必须有命令、输出摘要、测试名或报告路径；`skipped` 测试等于未通过；模拟/注入测试不得写成真机结果。
5. **变更**：需求/契约/阈值变更走 ADR 修订并同步本文件；发现口径冲突先停该验收项，由队长裁决，不各自解释。
