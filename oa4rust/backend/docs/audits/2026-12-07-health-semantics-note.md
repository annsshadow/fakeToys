# 系统运行概览健康语义复核（2026-12-07）

本文件为 t29「R6-C 系统运行概览健康语义复核与知识库固化」的只读复核结论；不改业务代码、不提交 git。

## 结论
- 当前 HEAD 未发现「以应用创建时间冒充服务健康」的问题；原审计所指缺陷已在基线修复，无重复改写必要。
- 系统运行概览日志摘要字段契约（operation_type / create_time 双信封）完好，未被破坏。

## 证据（file:line）
- oa4rust/frontend/apps/desktop/src/views/SystemOperationsView.vue:21 —— 运行状态区显示「最近创建 {{ app.createTime }}」，语义明确为应用创建时间，非健康状态。
- 同文件 :24 —— 明示「服务健康暂无已注册端点，状态以 — 占位，不造假」，缺失以 — 占位并标注数据源。
- 同文件 :33 —— 应用与部署区显示「创建时间 {{ app.createTime }}」，语义与上一致。
- 同文件 :45-46 —— 日志摘要按真列 log.operation_type / log.create_time 取值（非旧错配 operation/createTime）。
- 同文件 :49 —— 日志摘要跳转 /app/admin/log-viewer（t17 R3-A 导航收敛后的权威单入口；旧 /app/admin/logs 已降为一层 redirect）。
- oa4rust/frontend/packages/apis/src/domainFacades.ts:98-101 —— systemAdminService.listApplications→'/api/program_center/application/list'、listLogs→'/api/log/list'，仅包裹已注册 GET 端点，不改动词/路径/响应形状。
- oa4rust/frontend/apps/desktop/src/views/R88.systemOpsLogFields.contract.test.ts:22 —— STRICT=true 硬断言开关；:39-48 mock 真行仅含 operation_type/create_time 等八真列、禁塞错配字段；:101-114 三点实证与 STRICT 字段断言；:126-143 jsdom 真挂载验证摘要显示真值而非破折号。
- oa4rust/frontend/apps/desktop/src/views/R39.systemOperations.contract.test.ts:64-82 —— ④字段按名显式取值，断言 log.operation_type / log.create_time、禁位置拆分、门面端点真注册、视图不写死端点。

## 验证记录
- pnpm typecheck：exitCode=0（6/7 workspace projects 通过）。
- R88.systemOpsLogFields.contract.test.ts：4/4 通过（双信封契约绿、健康语义相关断言绿）。
- R39.systemOperations.contract.test.ts：5 项中 4 项通过；④字段按名断言（含 :71-72 log.operation_type/log.create_time）与 ①②③ 全绿；唯 ⑤诚实占位与真链接 中 :91 断言 to="/app/admin/logs" 与当前 HEAD :49 的 /app/admin/log-viewer 不一致而失败。两项契约合计 8/9 通过。
- 该 :91 失败为 t17 R3-A 日志入口收敛（/app/admin/log-viewer 升为权威单入口，/app/admin/logs 降为一层 redirect）遗留的陈旧导航链接断言，非健康语义问题，属本任务写范围外（本任务仅写本笔记、不改业务代码与测试），建议由契约基线同步 follow-up 处理（参照 t39）。

## 边界
- 本笔记仅记录结论与 file:line，不含任何真实凭据、域名、IP 或个人环境信息。
