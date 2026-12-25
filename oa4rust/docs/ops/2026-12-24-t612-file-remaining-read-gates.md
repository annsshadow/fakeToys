# t617 file 剩余越权读口 Session 与归属门控（修 t612）

## 元数据（6 项）

- 任务: t617（attempt 2，修 t612 只读巡检候选 1/2/3）
- 日期: 2026-12-24
- 状态: PASS（真库 RED→GREEN + 变异反证 + lib 137/0/29 + cargo check --tests + rustfmt）
- 范围: 仅 `oa4rust/backend/crates/file_assemble_control/` 与本台账
- 提交: 追加提交（不改写历史提交）
- 关联: t612 只读巡检、t596 台账 `2026-12-24-t590-file-attachment-list-gates.md`

## 依据

t612 只读巡检（HEAD 含 t596 `6ce402ef1`）在 `oa4rust/backend/crates/file_assemble_control` 指出 3 条仍开放的越权读口：
1. `share_list_att_share_shareId_folder_folderId` 无 Session 且 `let _ = share_id` 忽略分享 ID，登录用户凭任意 `shareId` + 他人 `folderId` 可枚举目录内文件元数据（4 条路由别名：`routes.rs:171-172,260-261`）；委托包装 `share_list_folder_share_shareId_folder_folderId` 同样无门。
2. `folder_id` 与委托 `folder2_id` 无门按目录 id 读任意目录 `name/person/superior`（`routes.rs:163,167,241,246`）。
3. `editor_list` 无门返回全站 `DISTINCT person`（`routes.rs:151,236`），前端 `oa4rust/frontend/packages/apis/src/index.ts:584 editorApi.list()` 有真实调用。

沿用同 crate 既有口径：`require_session`（`lib.rs:58`）、`shared::middleware::require_owner`（admin 放行）、`shared::middleware::is_admin` 与 t596 的 `AND (person = $N OR $M::boolean)` 属主过滤。公开分享 token 通道按 idor-register 已登记语义保留，不误伤正常分享下载与接收。

## 改动

- `oa4rust/backend/crates/file_assemble_control/src/lib.rs`：
  - `editor_list`（`:2347`）：加 `session: Option<Extension<Session>>` + `require_session` + `is_admin`；SQL 加 `AND ($1::bool OR LOWER(TRIM(person)) = LOWER(TRIM($2)))`，非 admin 仅返回自身 person，admin 可见全站。
  - `folder_id`（`:3107`）：加 `session: Option<Extension<Session>>` + `require_session`，查到行后按 `FILE_FOLDER.person` 调 `require_owner`（admin 放行），未找到仍 `error("folder not found")`；`folder2_id`（`:3203`）透传 session。
  - `share_list_att_share_shareId_folder_folderId`（`:3793`）：加 `session: Option<Extension<Session>>` + `require_session` + `is_admin`；校验 `FILE_SHARE` 行存在且未失效（`valid_time IS NULL OR valid_time > NOW()`），否则 403；目录存在时要求 `FILE_FOLDER.person` 与分享属主一致（admin 放行），否则 403；SQL 追加 `AND (person = $2 OR $3::boolean)`（分享属主/admin），不再忽略 `shareId`。`share_list_folder_share_shareId_folder_folderId`（`:3853`）透传 session。
- `oa4rust/backend/crates/file_assemble_control/tests/t617_file_remaining_read_gates_contract.rs`（新增）：真库契约覆盖 4+4+2 条路由别名，逐条断言匿名 401、B 越权 403/不含 A canary、属主 A/admin 200；分享组额外断言失效分享 403 与持 A 有效分享 token 可访问 A 目录（公开通道不回归）。

## 验证

- RED（修复前，真库 `DB_REQUIRED=1`）：契约失败于 `匿名不得读取 /file/share/list/att/share/t617-share-bob/folder/t617-folder-alice left: 200 right: 401`。
- GREEN（修复后）：`t617_file_remaining_read_gates_contract` `1 passed; 0 failed; 0 ignored`。
- 变异/父版反证：临时移除 `folder_id` 的 `require_owner` 后，契约失败于 `B 不得读 A 目录 /file/folder/t617-folder-alice left: 200 right: 403`；恢复后复跑通过。另移除 `editor_list` 归属过滤亦被契约检出（500 参数不匹配），已恢复。
- 既有测试不回归：`cargo test -p file_assemble_control --lib` `137 passed; 0 failed; 29 ignored`；`t596_attachment_list_gate_contract` `1 passed`；`t352_file_download_gate_contract` `1 passed`（公开分享下载通道未误伤）。
- `cd oa4rust && cargo check --tests -p file_assemble_control`：`Finished dev profile`，0 error。
- `rustfmt --edition 2024 --check` 本次改动 `src/lib.rs` 与 `tests/t617_file_remaining_read_gates_contract.rs`：0 diff。
- 测试库使用本地占位连接 `postgres://<user>:password@<host>:<port>/<db>`，未向仓库写入真实地址、端口或凭据。

## 结果

t612 三条候选全部收口：分享目录列表不再忽略 shareId 且按分享属主/目录归属过滤；目录详情须 Session + owner；editor_list 非 admin 仅返回自身 person。路由与信封形状不变，公开分享 token 通道及 t596 7 个列表读口无回归。仅暂存并提交 file crate 与本台账，在途 attendance t595、cms t607 与 `augmentor/web/pnpm-lock.yaml` 未触碰。

## 遗留风险

- `share_list_att` 的合法分享 token 仍允许持 A 有效 shareId 的登录用户读取 A 目录下 A 的文件，这是 idor-register 已登记的公开分享能力；若后续要求分享接收人仅能按 `fileId` 取单文件，需要同步调整公开分享协议与前端。
- 非 admin 的 `editor_list` 只返回自身 person，若前端依赖全站编辑者下拉，需由具备 admin 权限的账号调用；本次未修改前端以遵守隔离范围。
- `attachment2_exist_file_fileMd5`（MD5 存在性 oracle）与 `file_list_unused_referencetype_cmsdocument_manage`（全站未引用文件元数据）仍为 t612 记录的次要候选，未在本任务范围。
