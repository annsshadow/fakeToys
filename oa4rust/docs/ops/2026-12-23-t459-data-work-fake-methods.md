# t459：surface `/data/work/{id}` 假写方法与路径提取修复（t478 返工更正）

## 背景

t454 契约普查报出两条 mismatch：

- M1：`processplatform_assemble_surface/src/routes.rs` 把 PUT/POST/DELETE
  `/processplatform/assemble/surface/data/work/{id}` 都绑到只读的
  `data_work_id`（`processplatform_service_processing/src/lib.rs`，仅 SELECT），
  写方法会返回 200 success 但不落库。
- M2：surface 的 `DELETE /data/work/{id}` 是单段，而 `data_work_id_delete`
  声明 `Path<(String, String)>`，请求在路径反序列化阶段即失败（axum 0.8
  `PathRejection::WrongNumberOfPathArguments` 为 500）；
  且同路径 `delete(data_work_id)` 绑的是只读 handler。

attempt 2 曾标记完成，但 HEAD 无对应提交、routes 仍是旧绑定；本 attempt 重新实现。

## 根因（按 t478 返工更正）

- M1：surface 路由表把读 handler 复用到写方法上；真正的保存端点在 service
  侧 `processplatform_service_processing/src/routes.rs`
  `PUT /processplatform/service/processing/data/work/{id}` → `u2::data_work_update`
  （前端 `domainFacades.ts` 的 `saveFormData`/`saveWorkData` 调的也是这条）。
- M2：surface `DELETE /data/work/{id}` 单段路由的 `data_work_id_delete`
  曾声明 `Path<(String, String)>`，二元组提取器与单段路径不匹配，在
  axum 路径反序列化阶段直接失败（`Wrong number of path arguments for
  Path. Expected 2 but got 1`，HTTP 500），请求永远到不了 `u4_require_work_owner`
  的会话门。
- `data_work_id_delete` 修为 `Path<String>` 后，surface 单段 DELETE 才可达。

### 已撤回的错误表述（t478 FAIL 证据）

原台账把 M2 写成「同一个 `data_job_job` 同时被 surface 单段路由和
service 两段路由复用，固定二元组提取器无法同时匹配两种段数」，并声称
`GET/PUT /data/job/{job}`「修复前 400 RED」——与源码不符，现撤回：

- **两个同名但独立的 handler**，并非同一函数复用：
  - `processplatform_assemble_surface/src/data.rs:31`
    `pub async fn data_job_job(Path(job): Path<String>, Extension(pool): Extension<Pool>, ...)`
    由 `surface/src/routes.rs:831` 的 `GET /processplatform/assemble/surface/data/job/{job}` 绑定；
    无 session 门、无 auth middleware，只读库返回数据；始终是 `Path<String>`，
    从未出现单段 400。
  - `processplatform_service_processing/src/lib.rs:2745`
    `pub async fn data_job_job(pool, session, Path(params): Path<Vec<String>>)`
    由 `service_processing/src/routes.rs:86` 的
    `GET /processplatform/service/processing/data/{job}/{job}` 两段路由绑定，
    调用 `u4_session(session)?` 与 `u4_require_work_read_access`。
  - 提交 `9874eeab8` 改的是 service_processing 的同名 handler（两段路由）；
    surface 的 `data_job_job` 未被该提交改动。因此原先
    `t459_data_job_single_segment_reaches_session_gate` 在父版/子版均无库 503、
    真库下子版 500，是无区分力用例，已删除。
- surface 上 `PUT /data/job/{job}` 曾绑只读 `data_job_job` 构成 200 假写；
  该别名已由 `0a6341c8c`（t442）从 `surface/src/routes.rs` 移除，并由
  `t442_data_job_put_is_not_fake_success` 断言 405。HEAD 已无此假写。

## 修复

- `processplatform_assemble_surface/src/routes.rs`
  - 移除 `put(data_work_id)` 与 `post(data_work_id)`；axum 对同一路径未注册的
    方法返回 405。
  - `delete(data_work_id)` 改为 `delete(data_work_id_delete)`。
- `processplatform_service_processing/src/lib.rs`
  - `data_work_id_delete` 改用 `Path<String>`，接 surface 单段 DELETE。
  - `data_job_job` 改用 `Path<Vec<String>>` 取首段为 job id（两段路由保持兼容，
    但并非 surface 单段 400 的修复）。

## 验证

- `cargo check -p processplatform_assemble_surface -p processplatform_service_processing`：通过。
- `cargo check -p processplatform_assemble_surface --tests`：通过。
- 定向离线 RED→GREEN（真实可达路由）：
  - `t459_data_work_write_methods_are_not_fake_success`：PUT/POST
    `/data/work/{id}` 必须 405（修复前落到读 handler，为 401）。
  - `t459_data_work_delete_reaches_owner_gate`：DELETE `/data/work/{id}`
    无会话必须先过路径提取、到达 `u4_require_work_owner` 的 `u4_session` 门
    返回 401（修复前 `Path<(String, String)>` 路径提取 500 RED；实测 RED 响应体
    `Wrong number of path arguments for Path. Expected 2 but got 1`）。
  - 已删除无区分力的 `t459_data_job_single_segment_reaches_session_gate`。
- 完整测试运行受本机 `printpdf` 链接问题阻塞：
  `x86_64-w64-mingw32-gcc ... export ordinal too large: 78491`。已按仓库已知
  办法带 `RUSTFLAGS="-C link-arg=-Wl,--exclude-all-symbols"` 成功跑通。

## 未完成 / 后续

- 有可链接环境时运行上述两条测试并补齐真库臂（非属主 403、属主 200、
  DELETE 软删后 `deleted_at` 非空）。
- `data_work_id_delete` 的 DELETE 绑定目前只有代码与 owner 门证据，缺少无库
  可区分的断言（本返工已补 `t459_data_work_delete_reaches_owner_gate`）。
  **t535 更正**：该断言只证明无会话 401，而父版绑只读 `data_work_id` 时同样
  401（来自 `u4_session`），无区分力；已改为真库内容锚点并证明父版 RED，
  详见 `oa4rust/docs/ops/2026-12-24-oa4rust-t535-t459-m2-discriminating-test.md`。
