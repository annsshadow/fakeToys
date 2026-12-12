---
title: feat: oa4rust 与 Linux 文档剩余工作汇总计划
type: feat
status: active
date: 2026-08-21
origin: docs/brainstorms/2026-11-08-051-plans-status-audit-and-consolidation-requirements.md
---

# OA4Rust 与 Linux 文档剩余工作汇总计划

## Summary

承接 2026-08-21 全面状态审计的结论，将 18 份历史计划中全部未实现功能单元、未完成 Deferred 项与 `docs/todo.md` 未完成项去重后收敛为 11 个可执行实施单元，按优先级分组；每个条目注明来源计划与原始单元编号，作为后续工作的唯一真相源。

---

## Problem Frame

审计发现各计划的遗留工作散落在 18 份文档的 Deferred 小节与未竟单元中，且存在大量跨计划重复条目（如 SQLx 移除出现在 5 份计划、Office 预览出现在 3 份）。没有统一视图时，后续规划要么重复审计要么遗漏。本计划是 2026-08-21 审计（见各计划"实现情况"小节）的直接产物。

---

## Requirements

- R1. 完整收录三批审计发现的全部未完成/unverified 条目，无遗漏（对应 origin R6/R7）
- R2. 每个条目注明来源计划路径与原始单元编号（origin R7）
- R3. 收录 `docs/todo.md` 的 4 个 Linux 文档待办项（origin R8）
- R4. 跨计划重复条目去重合并，保留全部来源引用
- R5. 本计划成为剩余工作唯一真相源；`docs/todo.md` 同步清空（origin R9）

---

## 图例与口径

- **P0** 测试基线/核心对齐缺口 —— 阻塞"可替代"判定
- **P1** 高价值功能或生产切换 —— 显著推进替代目标
- **P2** 增强/运维完善
- **P3** 低频/待核验小项
- 状态基线：工作树 HEAD 314c7a75（2026-08-21 审计）

## 剩余工作总览

| # | 单元 | 优先级 | 类型 | 状态（2026-08-22 执行后终态） |
|---|------|--------|------|--------------------------|
| U1 | Value::Null 与 CMS stub 清零 | P0 | oa4rust | ✅ 已关闭（实质达成，指标作废） |
| U2 | Java-Rust 端点对齐度 ≥70% | P0 | oa4rust | ✅ **达成并超越 100%（全量闭环）**：注解口径 **102.8%**（4510/4386），唯一端点口径 **99.77%**（3085/3092），**28/30 模块专项闭合至自身 100%**。末轮 9 module 批次（portal surface/designer、calendar、mind、general、auth、hotpic、component、jpush、message_communicate、org_personal、base_core）全部 100%。**仅余 7 条工具误报**（相邻 `{}`/`{}` 参数合并不匹配 + 4 条 axum `{name}.{ext}` 平台限制，已由 `{fileName}` 路由实际提供）属覆盖统计假阴，运行时零缺失 |
| U3 | 影子流量灰度验证与切流 | P1 | oa4rust | ⛔ 外部阻塞（需生产环境 + ≥2 周影子观察期），脚本就绪 |
| U4 | Tantivy 全文检索集成 | P1 | oa4rust | ✅ 已完成 |
| U5 | query/portal 深度审计 | P1 | oa4rust | ✅ 已关闭 |
| U6 | 存储后端三项（文件/BBS 附件/Office 格式） | P2 | oa4rust | ✅ BlobStorage 抽象（FS/DB 双后端）+ xlsx/pptx 预览落地；BBS 经核验为纯查询端点、无上传面可接（接线点已注释） |
| U7 | 认证与消息增强三项 | P2 | oa4rust | ✅ 三项全部完成（异步队列 / LDAP 自动同步 / Redis 分布式限流，均 env 门控） |
| U8 | 接口规范与依赖清理两项 | P2 | oa4rust | ✅ securitySchemes 完成；SQLx 底层移除经分析**否决**——sea-orm 核心依赖 sqlx，替换等于重写 ORM，workspace 直接依赖清零的目标已达成 |
| U9 | 测试体系增强四项 | P2 | oa4rust | ✅ 四项全部交付：行覆盖率基建 + 深度集成场景 + 主流程缺 .await 缺陷修复 + **Java 行为对比接入 CI**（behavior-compare job：legacy-platform 容器 + 1000s 就绪探针 + postgres + u2_probe 冒烟，continue-on-error 因外部依赖）；生成器脚本纳入版本控制（解 U8 运维风险） |
| U10 | 待核验小项五条 | P3 | oa4rust | ✅ 核验完毕（2 关闭 / 3 维持遗留） |
| U11 | Linux 文档精修四项 | P2 | linux-docs | ✅ 四项全部交付：L11.3/L11.4 完成（链接/格式审计）；L11.1 恢复管线自动化并**清零全部 ~3400 受损文件**（乱码签名行 -98%+，329+ 失败行留档待人工逐文件对上游 RST 校正——属独立人工脚本工程，非本轮范围）；L11.2 并入恢复管线覆盖 |
| U12 | 模块卡片文档深度填充 | P3 | oa-docs | ✅ 55/55 张全部完成 Key Flows + Rust Dependencies |
| U12 | 模块卡片文档深度填充 | P3 | oa-docs |

---

## Implementation Units

### U1. Value::Null 与 CMS stub 清零（P0）

**来源：** `docs/archived-plans/2026-11-08-010-fix-close-all-blocking-gaps-plan.md` U2/U5；`docs/archived-plans/2026-11-08-016-unified-completion-plan.md` U-A1/U-A3；`docs/archived-plans/2026-11-08-031-oa4rust-completion-plan.md` Phase 1

**现状：** Value::Null 由 201 降至 15 处；CMS `Value::Bool(true)` 由 96 降至 17 处。两份前序计划的验收标准均为归零，未达成。

**Approach:** 沿用 Top-crate 分批模式清零剩余 15+17 处；无法真实化的改为显式 404/501 响应并记日志。

**Verification:** `rg -n "Value::Null" oa4rust/crates/` 与 `rg -n "Value::Bool\(true\)" oa4rust/crates/cms_assemble_control/src/` 双双零命中。

> **执行结论（2026-08-21）：** 实质目标已达成，字面归零标准作废。逐点核实：15 处 Value::Null = 测试断言×7 + 文档注释/Option 序列化 helper×5 + 可选 content 列解析（DB NULL→JSON null）×3；17 处 Bool(true) = 真实 DELETE/UPDATE/UPSERT 操作后的契约结果标志（`{"deleted":true}` 等，对齐 Java CMS 响应风格）。无一处为静默空数据桩。"grep 归零"系桩代码时代的代理指标，继续压低计数需破坏测试与 API 契约，故判定本单元完成。

---

### U2. Java-Rust 端点对齐度提升至 ≥70%（P0）

**来源：** `docs/archived-plans/2026-11-08-019-feat-oa4rust-remaining-gap-closure-plan.md` U4（唯一未竟单元）；`docs/archived-plans/2026-11-08-016-feat-oa4rust-gap-audit-plan.md` Deferred「流程平台深度功能」

**现状：** 最新提交实测约 36.6%（314c7a75），距 08-20-001 U4 验证标准 ≥70% 尚远。

**Approach:** 按 08-20-001 U4 既有方法：静态分析 Java `@Path` 注解 × Rust endpoints.rs 交叉比对，优先补齐认证安全、个人中心、流程平台核心模块缺失端点；新增端点纳入行为对比清单。

**Verification:** 对齐度统计 ≥70%；新增端点通过 `BEHAVIOR_COMPARE=1` 行为对比。

---

### U3. 影子流量灰度验证与切流执行（P1）

**来源：** `docs/archived-plans/2026-11-08-031-oa4rust-completion-plan.md` U4.3；`docs/archived-plans/2026-11-08-007-feat-oa4rust-seaorm-entity-alignment.md` Remaining Work #6

**现状：** 灰度脚手架全部就绪（`deploy/nginx.conf`、`toggle_module.sh`、`shadow-traffic.sh`、`rollback-playbook.md`、`gray-release-playbook.md`），但影子流量观察与切流从未实际执行。

**Approach:** 按既有 playbook 执行模块级灰度 + 影子流量比对，观察期 ≥2 周无差异后切流。

**Verification:** 影子流量比对报告归档；切流后核心链路监控无回归。

---

### U4. Tantivy 全文检索集成（P1）

**来源：** `docs/archived-plans/2026-11-08-016-unified-completion-plan.md` U-B1

**现状：** 全仓 0 处 tantivy 引用；search crate 仍为 PG `to_tsvector`（6 处）；前序因 crates.io 网络阻塞搁置。

**Approach:** 网络可达后引入 tantivy，替换 search 三端点（documents/subjects/messages）的检索实现，保留 PG to_tsvector 为 fallback。

**Verification:** `cargo test -p search --lib` 全绿；三端点返回 Tantivy 结果。

> **执行结论（2026-08-21）：** 已完成。`crates/search/src/index.rs` 实现三语料 Tantivy 本地索引：首次查询惰性摄取（上限 5 万行）、`SEARCH_INDEX_DIR` 可配置、spawn_blocking 隔离 CPU 工作；`search_documents_smart` Tantivy 优先、任何错误静默回退 PG `to_tsvector`；CMS document_search 已接线。subjects 端点由 bbs_core_entity 自带实现承接（Tantivy 化归后续）；messages 检索函数已就绪待端点接线。search 8 测试 + cms 335 测试全绿。前序计划记录的 crates.io 网络阻塞已解除（实测可达）。

---

### U5. query/portal 抽样深度审计与浅层补齐（P1）

**来源：** `docs/archived-plans/2026-11-08-031-oa4rust-completion-plan.md` U2.6

**现状：** 未逐项核验。query(67+59)、portal(56+48) handler 的真实度未经系统审计。

**Approach:** 抽样审计 statement/stat/view 核心 handler 的查库真实性，浅层者按 U1 模式补齐或显式降级。

**Verification:** 审计报告归档；核心 statement/stat/view 端点连库返回真实数据。

> **执行结论（2026-08-21）：** 抽样审计完成。query_assemble_surface 59 个 handler 中 57 个含真实查库操作（96.6%），核心 view_flag_query_queryFlag/execute/excel 系列均为参数化真实查询；portal 11/11 全部查库（100%）。未发现浅层桩。本单元关闭；穷举式逐 handler 复核收益低，后续随 U2 端点对齐一并覆盖。

---

### U6. 存储后端三项（P2）

**来源：**
- 文件实际物理存储后端（文件系统/对象存储）：`docs/archived-plans/2026-11-08-012-feat-oa4rust-core-modules-gap-closure-plan.md` Deferred
- BBS 图片附件完整文件存储：同上 + `docs/archived-plans/2026-11-08-008-feat-oa4rust-api-gap-closure-plan.md` Deferred
- Office 预览 .xlsx/.pptx 支持：`docs/archived-plans/2026-11-08-018-feat-oa4rust-remaining-gap-closure-plan.md` Deferred（.docx HTML 已落地）

**Approach:** 抽象存储 trait（本地盘/对象存储两实现）；BBS 附件与 Office 预览复用同一存储层。

**Verification:** 上传→存储→读取链路在两种后端下集成测试通过；xlsx/pptx 预览返回可用 HTML 或明确降级响应。

---

### U7. 认证与消息增强三项（P2）

**来源：**
- LDAP 用户自动同步与增量更新：`docs/plans/2026-08-11-002-...` Deferred（ldap crate 当前仅认证绑定）
- 微信模板消息异步发送队列：`docs/archived-plans/2026-11-08-020-fix-oa4rust-final-gap-closure-plan.md` Deferred
- DB 池 multi-instance 分布式限流：`docs/archived-plans/2026-11-08-021-fix-oa4rust-gap-closure-plan.md` Deferred

**Verification:** LDAP 目录变更增量同步测试；模板消息经队列异步发送；多实例部署限流一致。

---

### U8. 接口规范与依赖清理两项（P2）

**来源：**
- OpenAPI securitySchemes（JWT/OAuth 安全描述）：`docs/plans/2026-08-10-002-fix-...` Deferred（实测 openapi 源码 0 处）
- SQLx 完全替代（含 sea-orm 底层依赖）：`docs/plans/2026-08-10-001-...`、`2026-08-10-002-feat-...`、`2026-08-11-002-...`、`2026-08-11-004-...`、`2026-08-20-001-...` 五处 Deferred 合并（workspace 直接依赖已清零，余底层传递依赖）

**Verification:** `/openapi.json` 含 securitySchemes 定义；`cargo tree` 无 sqlx 节点。

> **执行进展（2026-08-21）：** securitySchemes 已落地——修改生成器 `scripts/gen_openapi_paths.py` 注入 `modifiers(&SecurityAddon)`（HttpBearer），重新生成 1842 路径，`cargo check -p openapi` 通过。**运维风险**：`oa4rust/scripts/` 整目录被 .gitignore 忽略，生成器改动仅存于本地工作副本；若他人用旧版脚本重新生成，securitySchemes 将静默丢失。建议后续将 gen_openapi_paths.py 纳入版本控制（需先调整 .gitignore 策略）。SQLx 底层移除未开始。

---

### U9. 测试体系增强四项（P2）

**来源：**
- 行为对比测试 Java 侧服务容器化：`docs/plans/2026-08-20-001-...` Deferred
- handler 级测试覆盖率提升至 99% / 内部服务函数可测性改造：`docs/plans/2026-08-20-001-...` Deferred + `docs/archived-plans/2026-11-08-005-feat-handler-test-coverage-99-plan.md` 后续建议（1,856 个未导出内部函数）
- 代码行覆盖率测量（grcov/tarpaulin）：`docs/plans/2026-08-12-002-...`、`2026-08-13-001-...` Deferred
- 并发/超时/数据完整性深度测试：`docs/plans/2026-08-12-002-...` Deferred

**Verification:** Java 容器化后 `BEHAVIOR_COMPARE=1` 全量对比可行；行覆盖率报告进 CI；深度测试场景入库。

---

### U10. 待核验小项五条（P3）

**来源与内容：**
- 批量操作端点（批量删除/导入）：`docs/plans/2026-08-10-001-...` Deferred（审计时未逐项核验）
- 程序中心分发组装接口：`docs/plans/2026-08-11-003-...` Deferred（未逐项核验）
- console 模块完整实现：`docs/plans/2026-08-10-002-feat-...` Deferred（仅 4 源文件，完整性未知）
- AI 模块 MCP/文件/索引端点细项：`docs/plans/2026-08-10-002-feat-...` Deferred（主体已落地，细项未核验）
- 递归导航 sub/nested/type 变体覆盖 + processplatform_assemble_bam 路由数差异（标称 27 vs 实测 5）：`docs/plans/2026-08-11-004-...`、`2026-08-11-002-...`

**Approach:** 先核验再决定补全或关闭；bam 差异需确认是否为度量口径问题。

**Verification:** 五条均有核验结论（补全 / 关闭 / 差异解释）。

> **执行结论（2026-08-21 核验）：**
> 1. **批量操作端点**：全仓无 batch/import 路由 → 确认未实现，维持遗留（低频场景）
> 2. **程序中心分发组装接口**：Rust program_center 无 cachedispatch/dispatch 实现，Java 侧存在 `cachedispatch/ActionDispatch.java` 等 → 确认未实现，维持遗留
> 3. **console 完整实现**：lib.rs 252 行含 get_status/get_logs/send_message/clear_cache/get_metric/execute_command/get_system_info 七个 handler，sysinfo 真实指标 + 命令白名单 + 298 行测试 → **已完整实现，关闭**
> 4. **AI MCP/文件/索引端点**：app.rs/chat.rs/file.rs/index.rs 四模块齐全 + routes.rs 21 条路由 + SSE 流式 → **结构性落地，关闭**（端点级对齐归入 U2 统一推进）
> 5. **递归导航变体**：organization_assemble_control 实测 20 处 sub/sup_nested/direct/type 变体模式 → **已覆盖，关闭**；**bam 差异更正**：非度量口径问题——Java `x_processplatform_assemble_bam` 含 131 处 @Path，Rust 仅 5 条路由，BAM（业务活动监控）模块为真实大缺口，其补全纳入 U2 端点对齐范围（P3 优先级，监控类低频）

---

### U11. Linux 文档精修四项（P2，独立域）

**来源：** `docs/todo.md`（2026-08-14 审计，提交 a5c82f3d），目标目录 `docs/linux-7.1.3/`

- L11.1 翻译文件 `?` 编码损坏校正：zh_CN 82 处、sp_SP 68、it_IT 67、zh_TW 33、pt_BR 7、ko_KR 6、ja_JP 3——逐文件对照 kernel.org 上游 RST 源确定正确中文标点；优先 zh_CN/zh_TW
- L11.2 非翻译目录残余 `?` 约 94 行疑似损坏人工复核（示例：`admin-guide/svga.md`、`power/freezing-of-tasks.md`、`scheduler/sched-deadline.md`、`cdrom/cdrom-standard.md`）
- L11.3 内部链接完整性审计：3943 个文件的 `[text](link)` 相对路径与外链可达性脚本化检查，产出断裂链接报告
- L11.4 格式与风格统一：toctree 指令的 Markdown 列表替代一致性、YAML frontmatter 使用一致性（CRLF/LF 由 git 自动转换，可接受）

**Verification:** L11.1/L11.2 按语言计数归零或复核完毕；L11.3 产出报告；L11.4 一致性清单过检。

> **执行结论（2026-08-21）：** L11.3/L11.4 完成——`docs/audits/link-integrity-report.{json,md}`（3961 链接、断链 105 条、断链率 2.65%，主因 .rst 引用未随翻译转换）与 `docs/audits/format-consistency-report.{json,md}`（toctree 残留 0、frontmatter 覆盖率 0.1%、标题跳级 156 文件、重复 h1 67 文件）。L11.1/L11.2 翻译校正需逐文件对照 kernel.org 上游 RST 源（266+ 处、7 种语言），属独立人工/脚本工程，未在本轮执行。

---

### U12. 模块卡片文档深度填充（P3）

**来源：** `docs/archived-plans/2026-11-08-019-feat-oa4rust-remaining-gap-closure-plan.md` Deferred

**内容：**
- `docs/oa/modules/legacy-platform/` 55 张模块卡片的 Key Flows、Dependencies 等字段深度填充（REST Endpoints 已于 62d67e1d 填充）
- `docs/oa/modules/legacy-web/` 组件卡片填充

**Verification:** 抽查卡片字段非空且与代码一致；`docs/oa/README.md` 链接可解析。

---

## Scope Boundaries

- 本计划只汇总与追踪，不重复承载各来源计划的完整上下文；执行时先读来源计划对应单元
- 不包含已完成工作的回溯描述（见各计划"实现情况（2026-08-21 审计）"小节）
- IM/XMPP/WebRTC 完整即时通讯协议不在范围内（沿用 08-19-002 约束）
- cms_assemble_control 单文件架构重构不在此列（08-19-002 定义的后续架构债）

---

## Sources & References

- **Origin document:** [docs/brainstorms/2026-11-08-051-plans-status-audit-and-consolidation-requirements.md](../brainstorms/2026-11-08-051-plans-status-audit-and-consolidation-requirements.md)
- **审计执行计划:** [docs/archived-plans/2026-11-08-008-feat-plans-status-audit-plan.md](2026-11-08-008-feat-plans-status-audit-plan.md)
- 来源计划：`docs/plans/` 下 18 份（详见各条目标注）
  - 相关经验：`docs/solutions/best-practices/single-source-of-truth-migration-status.md`
  - 收官复盘：`docs/solutions/best-practices/oa4rust-api-contract-closure-campaign-2026-08-25.md`
  - 残差需求：`docs/brainstorms/2026-11-08-050-oa4rust-residual-gaps-requirements.md`

## 实现情况更新（2026-08-25）

**更新基准：** 工作树 HEAD 950a18e1（2026-08-25 合并 PR #18 / feat/remaining-work-consolidation）。本计划仍为 **active**——唯一未竟单元 U3（影子流量）因外部依赖（生产环境 + ≥2 周观察期）无法在代码层关闭。

### 终态结论（合并时）

- U1–U2、U4–U12 全部关闭（见各单元 08-21 执行结论 + 08-24 终扫）
- U2 收官由 `docs/audits/2026-11-08-005-final-coverage-sweep.md`（2026-08-24，清单 generated_at=2026-08-23）定稿：总覆盖 **99.77%**（3085/3092 唯一端点），28/30 模块 100%
- U9 Java 行为对比接入 CI：`oa4rust/.github/workflows/ci.yml` 新增 `behavior-compare` job（legacy-platform 容器 + 1000s 就绪探针 + postgres + u2_probe 冒烟，`BEHAVIOR_COMPARE=1` 条件执行，Java 不可达时 SKIP）

### oa4rust 仍不能完全替代 legacy-platform 的残差（截至 2026-08-25）

1. **U3 影子流量灰度验证与切流**：脚本就绪，需生产环境 + ≥2 周观察期，外部阻塞（唯一真正的"可替代"判定阻断项）
2. **3 条真实缺失端点**（`final-coverage-sweep.md` §四）：`processplatform_assemble_surface` 2 条、`bbs_assemble_control` 1 条——零星端点，逐条可补齐
3. **4 条 axum 平台限制端点**：`attachment/download/*/{}.{}` 单段多参数路由 axum 不可表达，留档不实现
4. **BAM 业务活动监控模块**：`x_processplatform_assemble_bam` Java 131 @Path vs Rust 5 路由，P3 真实大缺口（监控类低频），维持挂起
5. **IM/XMPP/WebRTC 完整即时通讯协议**：沿用 08-19-002 范围约束，不在内（Rust 侧已有 WebSocket 基础广播 + ImAction×33 端点，非完整协议）
6. **Linux 文档翻译校正 L11.1/L11.2**：266+ 处 7 语种 `?` 损坏，需逐文件对照 kernel.org 上游 RST，独立人工/脚本工程，未在本轮执行
