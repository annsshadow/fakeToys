# t977 上传/下载安全审计（2026-12-21）

范围：`laiyipao/server` 与 `oa4rust/backend` 的 multipart / 文件上传、下载、静态文件、导出接口。
判据：路径穿越、无大小上限、无类型白名单、按用户 id 拼路径越权、临时文件不清理、并发同名覆盖。

## 1. laiyipao/server：无上传/下载面

取证（`grep`：`multipart|FormFile|ParseMultipartForm|os.Create|os.WriteFile|CreateTemp|MkdirTemp|ServeFile|FileServer|http.Dir`）：

- 生产代码中唯一的 `os.WriteFile` 在构建/测试 CLI：`cmd/vectors/main.go:244`、`cmd/tygen/main.go:67`、`cmd/playertest/main.go:632`；其余均为测试。无 multipart 解析、无上传端点。
- `internal/` 下无 `c.File / c.Attachment / c.Stream / c.Blob / c.Inline / io.Copy / http.ServeContent` 命中 → 无文件下发、无静态目录。
- 导出接口是唯一「下载」：`handlers_admin.go:455,490,728,793,1032,1150,1222,1363,1393,1602` 全部是**固定** `Content-Disposition` 文件名（`users.csv` 等），不含用户输入。
- 导出资源护栏：行数上限 `adminExportMaxRows`（`service/adminapi.go:935` 等）、字节预算 `ExportMaxBytes` 64 MiB（`config/config.go:201-209`）、并发闸门 `httpapi/export_gate.go`，且全部 admin 鉴权。
- `os.ReadFile` 只出现在配置/构建/测试路径（如 `config/config.go:87`），不是用户可控路径。

判定：**0 候选**（无上传、无路径拼接、无静态文件）。

## 2. oa4rust/backend：上传/下载族

取证（路由与实现）：

| 面 | 路由/实现 |
| --- | --- |
| file/attachment 上传 | `file_assemble_control/src/routes.rs:176-181,200+`；`lib.rs:435 upload_file`、`4109 u2_store_new` |
| cms 文件上传 | `cms_assemble_control/src/routes.rs:374,687,705-707`；`lib.rs:4007 file_id_upload` |
| IM 富媒体 | `message_assemble_communicate/src/lib.rs:1765` |
| excel/invoice | `general_assemble_control/src/routes.rs:39-53` |
| 下载/预览 | `file_assemble_control/src/routes.rs:127-148,204-228`；`lib.rs:1213 attachment_id_download`、`2874 file_id_download` |

既有护栏（file:line）：

- **文件名→路径**：`lib.rs:3957 u2_blob_key` 把 `\ /` 替换为 `_`、去控制字符/引号、剥离前导点并拒绝空/`.`/`..`；`shared_db/src/storage.rs:72-113 FsBlobStorage::resolve` 再拒绝绝对路径、盘符、`..`、Windows 保留设备名、尾点/尾空格与非法字符。
- **大小**：`lib.rs:4122 MAX_STORE_BYTES = 2 MiB`（公共存储口自查）；`shared_http/src/middleware/body_limit.rs` 的 `apply_body_limit` 对 Bytes/Json/Multipart 提取器兜底。
- **类型**：下载按后缀白名单 `lib.rs:3975 mime_for_file_name`；响应头经 `shared_http/src/response.rs:304 sanitize_mime` 与 `:279 attachment_disposition`（强制 attachment、中和引号/控制字符）。
- **越权**：附件读 `require_file_read_owner`（`lib.rs:1228,2918`）；x_file 读/删 `require_owner`（`:2893`）；上传目录归属 `:467`。远程 URL 拉取走 `shared_http/src/netguard.rs`（SSRF 防护）。
- **临时文件**：上传直接 `BlobStorage::put` 到最终 key，无临时文件；`x_blob_storage` 有主键，同名覆盖被 key 的唯一性约束。

### 候选（已修）：x_file.path 客户端可控 → BlobStorage 任意 key 读取

- 写入点：`lib.rs:505 create_file`、`:591 create_file_entity`、`:641 update_file_entity` 把请求体里的 `path` 原样写入 `x_file.path`（归属只校验行 creator）。
- 读取点：`file_id_download`（`:2874`）先按行 creator 过 `require_owner`，随后直接 `storage.get(x_file.path)`（`:2895-2898`）。
- 后果：用户可自建一行，把 path 指向他人 blob key（形如 `attachment/<他人 id>/<文件名>`），再下载自己的行即可读走他人字节（跨用户文件读，需知道 key）。同类 key 也存在于 `FILE_FILE.storage_key`。
- 修复（最小面，读边界）：新增 `u2_blob_key_owners`（收集该 key 在 `x_file.path` 与 `FILE_FILE.storage_key` 的**全部**归属）与纯判定 `u2_blob_read_allowed`（归属非空且全部等于调用者，admin 旁路；孤儿字节 fail closed）；`file_id_download` 读 blob 前校验，不符返回 403。不改 create/update 的自由元数据语义，也不影响既有下载流程（服务端生成 key 的归属就是上传者本人）。

## 3. 判定表

| # | 位点 | 文件名来源 | 保存路径 | 大小限制 | 类型校验 | 越权 | 判定 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | laiyipao 导出 ×10 | 固定常量 | 不进文件系统（内存 CSV） | 100k 行 + 64 MiB | n/a | admin 鉴权 | 非候选 |
| 2 | oa4rust u2_store_new | 客户端 filename | `attachment/{uuid}/{sanitized}` | 2 MiB | 下载时后缀白名单 | 行归属 + 读归属 | 非候选 |
| 3 | oa4rust upload_file | 客户端 filename | 同上 | body_limit | 同上 | folder/creator 校验 | 非候选 |
| 4 | oa4rust FsBlobStorage | key 组件 | `root/<key>` | n/a | n/a | n/a | 非候选（穿越/设备名已拒） |
| 5 | oa4rust attachment 下载/预览 | 行内 name | 行内 storage_key/content | n/a | sanitize_mime + attachment | require_file_read_owner | 非候选 |
| 6 | oa4rust file_id_download | 行内 x_file.path（客户端可写） | 任意 blob key | n/a | 后缀白名单 | **候选：跨用户读** | **已修** |

## 4. 注入反证

把 `u2_blob_read_allowed` 的 `owners.iter().all(...)` 改成 `any(...)`：

- `cargo test -p file_assemble_control u2_blob_read_allowed` → FAILED，
  `tests_u2.rs:434` 混合归属用例断言失败（`EXIT=101`）。
- 还原后 SHA256 `2849B2ED8C83C816A80E080733FEE059C1FAF6E644FE7375173BDD62041FB446` 与基线一致，再跑绿。

## 5. 门禁

- `cargo fmt -p file_assemble_control -- --check` → exit 0。
- `cargo test -p file_assemble_control` → 133 passed / 1 failed / 29 ignored。失败项 `tests::b3_non_admin_can_delete_own_file_entity`（`tests.rs:953`）报
  `Unavailable("database connection failed: error connecting to server")`：该用例未加 DB 跳过门，本机无 oa4rust PG 环境，属**既有环境性失败**，与本次改动无关（改动只在 `file_id_download` 读边界与纯判定函数）。
- `node scripts/check-docs-integrity.mjs` → 失效 0；tracked 7757；exit 0。
- 未改动 Go 代码，故 `gofmt`/`go vet`/Go 全量测试不适用；未涉及 admin/miniapp 前端，故 vitest 不适用。
- 说明：新增的 DB 归属查询只在真实库下执行；纯判定函数有单测，DB 分支需 PG 的集成用例未在无库环境运行（诚实标注）。
