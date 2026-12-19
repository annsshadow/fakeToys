# t634 剩余项：FS 后端敌意 key + 上传上限/临时文件现状（t636）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：`oa4rust/backend/crates/shared_db/src/storage.rs`（唯一代码改动）+ 本 note。

## 3) FS 后端（STORAGE_BACKEND=fs）对 Windows 敌意 key 的处理：**有缺陷，已修**

取证（`shared_db/src/storage.rs` 的 `FsBlobStorage::resolve`，改前 :72-89）：

- 已拒绝：空 key、绝对路径、`/`/`\` 开头、含 `:`（盘符 / ADS）、`.` 与 `..` 组件。
- **未拒绝**：Windows 保留设备名（`CON`/`NUL`/`AUX`/`COM1`/`LPT9`…）、尾点/尾空格段（Windows 会规范化，写 `a.` 实际落 `a`）、非法字符（`< > " | ? *`）与控制字符。

最小修复（同函数）：逐段检查
- `trim_end_matches(['.', ' ']) != name` → 拒绝尾点/尾空格；
- 主干名大写后命中 `CON/PRN/AUX/NUL` 或 `COM0-9`/`LPT0-9` → 拒绝；
- 含 `<>\"|?*` 或控制字符 → 拒绝。

新增测试 `fs_blob_rejects_windows_hostile_keys`（向量：`CON`、`a/NUL`、`aux/x`、`COM1`、`lpt9`、`foo.`、`foo `、`dir./x`、`a<b`、`a|b`、`a?.txt`；正向 `attachment/abc-123.bin` 必须放行）。

RED→GREEN：把判据改成 `if false && reserved` → `fs_blob_rejects_windows_hostile_keys ... FAILED`（`敌意 key 必须拒绝："CON"`）；还原后 SHA256 `B2CA74EACDDBF90378EF5C3A5C8A8B99B4F901956F62638D132506DA0B46EBA3` 前后一致，`fs_blob` 三测全过（3 passed）。

> 注：还原后第一次重跑仍是红，原因是文件 mtime 比构建旧、cargo 复用了注入后的测试二进制；touch 后重跑 3 passed。这是流程噪声，不是代码问题。

## 1) 上传大小/类型上限：**未确认**

- 已知：multipart 字段被整体读进内存（`file_assemble_control/src/lib.rs:441,1000,1580,2654`）。
- 未查完：`u2_read_multipart_upload` 内部是否有 `max_*`，以及 axum 的默认 body limit（2MB）是否覆盖这些路由或被人为放大。
- 下一步（未做）：读 `u2_support.rs` 的该函数与 `DefaultBodyLimit` 配置；若无限或过大，加配置化上限并回 413 + 测试。

## 2) 临时文件清理：**未确认**

- 已读的路径是「字节直接进 BlobStorage」（DB 或 FS 最终 key），没有中间临时文件。
- 未读完：压缩/解压、octet-stream、内容替换族（`file_assemble_control/src/lib.rs:4181,4271`）。
- 下一步（未做）：逐条读这些入口是否落 temp 文件、失败/取消时是否清理。

## 4) 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| `cargo +1.100.1 test -p shared_db --lib fs_blob` | 0 | 3 passed（含新用例） |
| `cargo +1.100.1 fmt --check` | 0 | 无 Diff |
| `check --workspace --all-targets` / `clippy -D warnings` / 带库测试 | SKIP | 本轮只改 shared_db 一个函数并跑了它的单测；全仓门禁未跑，如实标注 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
