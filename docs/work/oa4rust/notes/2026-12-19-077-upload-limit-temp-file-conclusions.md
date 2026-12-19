# t636 遗留：上传大小上限与临时文件清理的确定结论（t637）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：只读取证，**零代码改动**（两项均无缺陷）。
- 判据（任务给定）：无上限或大到可 OOM → 缺陷；失败/取消后残留临时文件 → 缺陷。

## 1) 上传大小/类型上限：**无缺陷，不需要修**

| 事实 | file:line |
|---|---|
| multipart 字段确实整体读进内存（逐个字段 `field.bytes()`，再 `data.to_vec()`） | `oa4rust/backend/crates/file_assemble_control/src/lib.rs:4096-4099`、`:4112`（调用点 `:441`、`:1000`、`:1580`、`:2654`） |
| 但路由外有**全局请求体上限**：`RequestBodyLimitLayer`（流层面）+ `DefaultBodyLimit::max(limit)`（提取器口径） | `oa4rust/backend/crates/shared_http/src/middleware/body_limit.rs:12-15`、`:58-63` |
| 默认 **2 MiB**（与 axum 内置默认一致，不改变未配置部署的行为） | `body_limit.rs:23-24`（`DEFAULT_REQUEST_BODY_LIMIT_BYTES = 2 * 1024 * 1024`） |
| 可配置：`REQUEST_BODY_LIMIT_BYTES`；非法值/0 **启动即失败**，不存在「关闭上限」 | `body_limit.rs:26-27`、`:39-55` |
| 已知 Content-Length 超限：不进 handler，直接 413；chunked：读过上限即 413 | `body_limit.rs:12-14` |

结论：内存峰值被全局上限约束（默认每请求 ≤2 MiB；运维放大后仍是显式配置，不是无限），不构成「无上限/可 OOM」缺陷。若产品需要更大的附件上限，应调 `REQUEST_BODY_LIMIT_BYTES`，而不是改代码。

## 2) 临时文件清理：**无缺陷，不需要修**

| 事实 | file:line |
|---|---|
| 上传/内容替换路径把字节直接写入 BlobStorage（DB `x_blob_storage` 或 FS `<root>/<key>`），**没有中间临时文件** | `file_assemble_control/src/lib.rs:2886`、`:3886-3887`、`:4271`（内容替换族） |
| 全仓 `tempfile|NamedTempFile|temp_dir()|TempDir` 命中只在**测试/迁移工具**里 | 测试：`file_assemble_control/src/tests_u2.rs:437`、`processplatform_assemble_surface/src/tests_u2.rs:913`、`shared_db/src/storage.rs:250/423/436/453`；迁移：`shared_db/src/migrate.rs:1008/1043/1075/1181` |

结论：生产路径没有临时文件可残留，失败/取消时不存在「残留临时文件」这一类缺陷，也就没有可写的失败注入测试。

## 3. 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| `cargo fmt --check` / `check --workspace --all-targets` / `clippy -D warnings` / 带库测试 | SKIP | 本单零代码改动（两项均无缺陷） |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
