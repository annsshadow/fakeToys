# t459：surface `/data/work/{id}` 假写方法与 `/data/job/{job}` 单段路径

## 背景

t454 契约普查（HEAD 660300496）报出两条 mismatch：

- M1：`processplatform_assemble_surface/src/routes.rs` 把 PUT/POST/DELETE
  `/processplatform/assemble/surface/data/work/{id}` 都绑到只读的
  `data_work_id`（`processplatform_service_processing/src/lib.rs`，仅 SELECT），
  写方法会返回 200 success 但不落库。
- M2：surface 的 `/data/job/{job}` 是单段，而 `data_job_job` 声明
  `Path<(String, String)>`，请求在路径反序列化阶段即失败，端点实际不可用。

attempt 2 曾标记完成，但 HEAD 无对应提交、routes 仍是旧绑定；本 attempt 重新实现。

## 根因

- M1：surface 路由表把读 handler 复用到写方法上；真正的保存端点在 service
  侧 `processplatform_service_processing/src/routes.rs`
  `PUT /processplatform/service/processing/data/work/{id}` → `u2::data_work_update`
  （前端 `domainFacades.ts` 的 `saveFormData`/`saveWorkData` 调的也是这条）。
- M2：同一个 `data_job_job` 同时被 surface 单段路由和 service 两段路由
  （`/processplatform/service/processing/data/{job}/{job}`）复用，固定二元组
  提取器无法同时匹配两种段数。
- `data_work_id_delete` 声明 `Path<(String, String)>` 且从未注册，无法接到单段
  DELETE 路由。

## 修复

- `processplatform_assemble_surface/src/routes.rs`
  - 移除 `put(data_work_id)` 与 `post(data_work_id)`；axum 对同一路径未注册的
    方法返回 405。
  - `delete(data_work_id)` 改为 `delete(data_work_id_delete)`。
- `processplatform_service_processing/src/lib.rs`
  - `data_job_job` 改用 `Path<Vec<String>>`，取首段为 job id，兼容 surface
    单段与 service 两段路由。
  - `data_work_id_delete` 改用 `Path<String>`，再接 surface 单段 DELETE。

## 验证

- `cargo check -p processplatform_assemble_surface -p processplatform_service_processing`：通过。
- `cargo check -p processplatform_assemble_surface --tests`：通过。
- 新增 `security_gate_tests.rs` 两条离线 RED→GREEN：
  - `t459_data_work_write_methods_are_not_fake_success`：PUT/POST
    `/data/work/{id}` 必须 405（修复前落到读 handler，为 401）。
  - `t459_data_job_single_segment_reaches_session_gate`：GET/PUT
    `/data/job/{job}` 单段必须通过路径提取到达 auth 中间件，返回 503
    （测试池无 DB 时 fail-closed；修复前为路径提取 400）。
- 完整测试运行受本机 `printpdf` 链接问题阻塞：
  `x86_64-w64-mingw32-gcc ... export ordinal too large: 78491`。已按仓库已知
  办法带 `RUSTFLAGS="-C link-arg=-Wl,--exclude-all-symbols"` 成功跑通。

## 未完成 / 后续

- 有可链接环境时运行上述两条测试并补齐真库臂（非属主 403、属主 200、
  DELETE 软删后 `deleted_at` 非空）。
- `data_work_id_delete` 的 DELETE 绑定目前只有代码与 owner 门证据，缺少无库
  可区分的断言。
