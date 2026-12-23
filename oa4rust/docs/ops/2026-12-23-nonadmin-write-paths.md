# 2026-12-23 t227 非 admin 写路径 F1-F4 修复

- 元数据补录（t267）：任务 t227 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（原台账未给 PASS/FAIL）

任务：t227（来源 t223 审计 / t228 复核）。范围仅 `oa4rust/`。目标：review 创建、
附件上传族、分享创建/下载、keylock 旧臂不再允许跨用户读写。

## F1 review 创建（processplatform_service_processing）

- 活路由 `routes.rs:182-183` → `u2.rs:1561-1587`，已 `require_admin_opt`：无会话 401、
  非 admin 403，reviewer 由请求体 `personList` 给出（admin 指定审批人）。
- `lib.rs:2548-2617` 另有两份同名死实现（无路由、无 Session、reviewer 直取 body）。
  本任务保留活路由既定的 admin 契约，给死实现补同一道门：
  `u2.rs:60` `require_admin_opt` 改 `pub(crate)`；`lib.rs` 两函数新增
  `session: Option<Extension<Session>>` 参数并最先调用
  `crate::u2::require_admin_opt(&pool.0, session...)`；
  `security_gate_tests.rs` 的 `review_chain_writes_reject_without_admin`
  扩为 6 个匿名 / 5 个非 admin 用例。
- 与任务字面的偏离：未实现「非 admin 属主 + reviewer 取会话身份」的更宽松路径。
  审批链写是系统级数据，活路由已被测试锁定为 admin-only，改成更弱的属主路径
  等于放宽既有契约。已向 captain 汇报，待确认。

## F2 附件上传族（processplatform_assemble_surface/src/attachment.rs）

七个写端点（upload/work、upload/work/callback、upload/workcompleted、
upload/save/as、save/as/mockputtopost、v2/upload/workorworkcompleted、
v2/upload/base64）此前只取会话、不校验 work 归属：

- work 族调 `u4_require_work_actor`（PP_C_WORK.xcreatorPerson）；
- workcompleted 调 `u4_require_ppc_actor(..., "PP_C_WORKCOMPLETED", ...)`；
- `v2/upload/workorworkcompleted/{flag}` 先查 `PP_C_WORKCOMPLETED WHERE xid=$1`
  决定落点，引用列改为单一内部常量 `"xwork"` 或 `"xworkCompleted"`；
  删除 `u2_support.rs:506` 旧注入 `"xwork" OR "xworkCompleted" = $7 --`。
- 语义：无会话 401（门先于任何 SQL）；非归属 403；admin 旁路与同 crate
  其它 work 端点同口径。

## F3 分享（file_assemble_control/src/lib.rs）

- `u2_share_create`：FILE_FILE 元数据查询加 `person = $2`（会话身份）；
  不存在或不属于本人统一 403（不区分，避免探测他人文件 id）。
- `share_download_share_shareId_file_fileId`（相邻 P1，t228 记录）：
  公开下载必须先命中 `FILE_SHARE(id=$1, file_id=$2, valid_time 未过期)`，
  不再无视 shareId 按 fileId 直取任意文件；无效/过期分享 404。

## F4 keylock（processplatform_assemble_surface/src/keylock.rs）

- 旧 `keylock_lock`（读）与 `keylock_lock_mockputtopost`（写）补会话门：
  无会话 401。
- 写臂再按持有者判定：`PP_C_KEYLOCK.xperson`（`u2_keylock_lock` 写入的持有者）
  等于本人或 admin 才可改；行不存在维持原有 `keylock not found` 信封；
  无持有者的遗留行只允许 admin。
- 审计备注：读臂 `keylock_lock` 未注册路由；`keylock_lock_mockputtopost` 注册在
  `routes.rs:462` 但没有 `{id}` 段（handler 取 Path<String>，axum 在进函数体前
  500），实际是死路径；`routes.rs:1338-1339` 的 u2 路由本就带会话并记录持有者。
  旧新两套键列不一致（旧用 xid/xwork，u2 用 xkey/xperson）留作遗留项。

## 验证

- RED 反证（F2）：临时 checkout HEAD 的 `attachment.rs`，新用例
  `t227_attachment_upload_requires_work_actor` 失败（他人 work 返回 200，
  期望 403），恢复后 GREEN。
- `cargo test -p processplatform_assemble_surface t227_` → 2 passed。
- `cargo test -p processplatform_assemble_surface u2b_tests` → 20 passed。
- `cargo test -p file_assemble_control u2_tests` → 32 passed（含新 F3 用例）。
- `cargo test -p processplatform_service_processing security_gate_tests`
  → 23 passed（含扩大的 review 链用例）。
- `cargo check` 三 crate `--tests` 通过；`cargo fmt` 已跑；
  `cargo clippy -p ... --all-targets -- -D warnings` 通过。

## 结果（t267 补录）

原台账无独立结果节，按「验证」节归纳（未新增读数）：越权访问恢复后 GREEN；`processplatform_assemble_surface t227_` 2 passed、`u2b_tests` 20 passed、`file_assemble_control u2_tests` 32 passed、review 链 23 passed。

## 遗留风险

- 分享修复只覆盖 FILE_FILE 的创建与下载校验；修复前已存在的、person 与
  file_id 不匹配的旧 FILE_SHARE 行仍可被下载（下载端未再校验文件归属）。
- keylock 归属检查与 UPDATE 非同一条语句（TOCTOU）；
  `keylock_u2_lock_mockputtopost` 与 lock 同名同体，语义待产品确认。
- 其余上传/下载族（attachment2、batch 等）不在本任务 F1-F4 字面范围。
