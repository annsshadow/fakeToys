# PhotoMosaic（照片拼贴）

> **项目英文名：`photomosaic`**（全小写，与代码目录 `photomosaic/`、包名 `com.faketoys.photomosaic`、文档站路径 `/photomosaic/` 一致）。这里指「用多张照片拼成一幅画 / 照片墙」，不是把画面打码的 pixelation。当前版本 **0.0.1**。

纯本机 Android 照片拼贴应用：从系统相册选取最多 **1000 张**照片，在手机本地拼成「主图马赛克」或「照片墙」，并由用户显式导出为 JPG 或 PNG。没有账号、没有云端、没有网络权限，也没有云备份或跨设备迁移。

## 核心能力

- **主图马赛克**：选 1 张主图，其余照片按 3×3 空间感知 Lab 色彩与纹理匹配，再逐格仿射校色贴近主图；细节密度最高 40×40 格。
- **照片墙拼贴**：按画幅与间距把照片排成整齐的照片墙。
- **本地优先**：系统 Photo Picker 授权的原件只读不写；解码后的私有工作副本存放在 `noBackupFilesDir`，导入有配额、去重、取消与启动恢复。
- **高清导出**：按设备内存与低内存标记提供 2K～12K 长边档；JPG 可选质量 92/97/100，PNG 无损不显示质量档；通过 MediaStore 或 SAF 由用户显式保存。
- **零权限隐私**：Manifest 无 `<uses-permission>`，禁止明文流量，禁止自动备份与设备间迁移；应用底部统一标注 `@annsshadow/faketoys · v0.0.1`。

## 文档导航

| 文件 | 内容 |
| --- | --- |
| [01-架构与实现.md](01-架构与实现.md) | 模块分层、导入与工作副本、拼贴引擎、本地高清导出与设备分级 |
| [02-使用与验证.md](02-使用与验证.md) | 操作流程、构建测试命令、验证记录、当前边界与版本约定 |

源码与构建说明见仓库根目录的 [`photomosaic/README.md`](../../../photomosaic/README.md)；过程契约与验收记录见 `docs/work/photomosaic/`。

## 版本约定

从 `0.0.1` 起步，每次实质修复或优化递增版本号；只有功能、画质、稳定性与设备覆盖都足够成熟时才进入 `1.0`。版本信息由 `photomosaic/app/build.gradle.kts` 的 `versionCode` / `versionName` 与 `res/values/strings.xml` 的 `app_version` 统一维护。
