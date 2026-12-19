# 文件上传/下载/预览路径审计（t634）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：`oa4rust/backend/crates/{file_assemble_control,processplatform_assemble_surface,shared_db}` 的文件类入口。零代码改动（未确认真缺陷）。

## 1. 入口与落盘位置

| 入口 | file:line | 落盘 / 文件名来源 |
|---|---|---|
| 附件上传（surface，multipart） | `processplatform_assemble_surface/src/lib.rs:143` 起；实现 `u2_support.rs:520` | 字节进 `BlobStorage`，key 由服务端生成 |
| 文件空间上传（file crate） | `file_assemble_control/src/lib.rs:436-451`、`:990-1038`、`:1570-1618`、`:2645-2683` | `BlobStorage put` + 回读校验（`:3886-3887`）；`x_file.path` 存 storage key（`:2886`） |
| 下载 / 预览 | `file_assemble_control/src/lib.rs:845/1246/1754`（`sanitize_mime` 设置 Content-Type）；`u2_support.rs:503-520` | 按元数据行的 storage key 读字节 |

## 2. 四项判据

| 判据 | 结论 | 证据 |
|---|---|---|
| 客户端文件名/路径穿越（`../`、绝对路径、盘符、UNC、保留名、尾点/尾空格） | **未发现穿越面**：客户端 `file_name()` 只存为展示名 `name`（`file_assemble_control/src/lib.rs:1002-1004,1029`、`:1582-1584,1609`、`:2656-2658,2683`），落盘位置由服务端生成的 storage key 决定；FS 后端还会拒绝 `..` 组件 | `shared_db/src/storage.rs:17`（key 中的 `/` 建父目录）、`:397`（`FsBlobStorage.resolve` 拒绝 `..`）、测试 `:396`「往返 + 目录穿越防护」 |
| 临时文件在失败/取消时清理 | **未确认**：已读路径没有临时文件（字节直接进 BlobStorage / DB）；其它上传族（octet-stream、解压）本轮未逐条读完 | `file_assemble_control/src/lib.rs:4181`（上传族注释起点）、`:4271`（内容替换族） |
| 上传大小与类型上游限制（防内存耗尽） | **未确认**：multipart 字段被整体读入内存（`u2_read_multipart_upload`），其内部是否限大小未核 | `file_assemble_control/src/lib.rs:441`、`:1000`、`:1580`、`:2654` |
| 下载按 id 授权（不按客户端路径） | **是**：先按 id 查元数据行（带会话/归属门），再用行里的 storage key 取字节 | `u2_support.rs:520-635`、`file_assemble_control/src/lib.rs:4018-4032` |

## 3. 未确证清单（不猜改）

- multipart 大小上限：需读 `u2_read_multipart_upload` 与 axum body limit 配置。
- 压缩/解压入口（zip/cfb/pdf 相关）与 octet-stream 上传的临时文件与失败清理。
- Windows 保留名（CON/NUL 等）在 `FsBlobStorage` 下是否被拒（当前只确认拒绝 `..`；默认后端是 DB 不落盘）。

## 4. 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| `cargo check --workspace --all-targets` / `clippy -D warnings` / `fmt` | SKIP | 零代码改动，如实标注 |
| 带库测试 | SKIP | 同上 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
