# R654 ProgramCenter Agent 启停恒错配 P2 真修复审计

## 一、结论与判级

- 缺陷：ProgramCenter Agent 主列表状态/按钮/动作恒错配，已停用 Agent 无法从主列表重新启用。
- 判级：沿用 R651c/t373 甄别结论 P2（真实功能缺陷，影响启停操作本身；存在 pcU6 prompt 输入 flag 的旁路可正确启用，故不 P1；无越权、无 PII 泄露、无写库损坏，故不 P1/P0；非纯文案，故不 P3）。本任务为 implementation，不出 finding 挑战既有判级。
- 数据面裁决：方案一——后端补返，前端零改。唯一写域为 `crates/program_center/src/lib.rs` 的 `agent_list_all` 一个 handler。

## 二、缺陷根因

- 前端 `ProgramCenterApp.vue:43` 状态、`:45` 按钮、`:924` toggleAgent action 三处判据均为 `a.enabled!==false`。
- 后端 `agent_list_all`（`crates/program_center/src/lib.rs:10298-10333`）SQL `:10303` 未 SELECT `enable` 列，map `:10313-10323` 只产 id/name/flag/description/creatorPerson/createTime 六键，无 `enabled`/`enable`。
- 响应无 `enabled` 键 → `a.enabled === undefined` → `undefined !== false` 恒 true → 状态恒「启用」、按钮恒「禁用」、action 恒 `disable`。
- `loadAgents`（`:497-503`）GET `/api/program_center/agent` 后 `agents.value = r.data ?? []`，无字段补全。
- DDL：`migrations/082_program_center_u2_closure.sql:6-7` 为 `x_program_agent` 补 `enable BOOLEAN NOT NULL DEFAULT TRUE`（实际 NOT NULL、默认 TRUE，非可空），032 建表时无该列。

## 三、修复（最小改动，仅两处）

1. SQL `:10303` SELECT 增 `enable` 列：`SELECT id, name, flag, description, enable, creator_person, create_time FROM x_program_agent WHERE deleted_at IS NULL ORDER BY create_time DESC`。
2. map 在 `createTime` 键后增一键：`("enabled".to_string(), Value::Bool(row.get::<_, Option<bool>>("enable").unwrap_or(false)))`。

- ★键名钉死：前端判据是 `a.enabled`，补返键名必须为 `enabled`；单 get `u3_agent_get_flag:10398` 用的是 `enable` 键，未照抄。
- null 兜底 false（fail-safe 禁用）；实际 DDL 为 NOT NULL，null 不会出现，与单 get `row.get::<_,bool>("enable")` 读法差异据实说明。
- 原六键、排序、`deleted_at` 谓词、`legacy_success` 包装、路由、前端、其他 handler（u3_agent_get_flag/u3_agent_set_enable/agent_delete_flag 等）全部零改。
- 行为变化：主列表由「恒启用/恒禁用按钮/恒 disable」变为「按 DB 真实 enable 显示」；已停用 Agent 可在主列表重新启用。

## 四、真测试（RED→GREEN，禁造绿）

- 契约：`crates/program_center/tests/r654_agent_list_enabled_contract.rs`（124 行），三臂。
  - (a) 后端补返：独占 PG scratch `r654_enabled_test`，seed 两行 agent（enable=true/false），直调 `program_center::agent_list_all(Extension(pool.clone()))` 取响应，断言 `enabled` 布尔键存在且值与 DB 一致、原六键保留。
  - (b) 源码守卫：读 `concat!(env!("CARGO_MANIFEST_DIR"),"/src/lib.rs")` 切 agent_list_all 段，断言 SELECT 含 `enable`、map 含 `("enabled", Value::Bool(...))`、`Option<bool>`兜底；并计算 `ProgramCenterApp.vue` SHA256 断言等于基线值（`19c0a36ca60e336c08dcf53d900738b2922b048e260d37fb0f4c2ca46695261e`），坐实前端零改。
  - (c) 前端判据印证：node + `ts.transpileModule` + `new Function` 真执行从 `ProgramCenterApp.vue:43/:45/:924` 提取的三处 `a.enabled!==false` 表达式，喂后端补返真实形状：`enabled:false` → 禁用/启用按钮/action=enable；`enabled:true` → 启用/禁用按钮/action=disable；真父六键无 enabled → 恒错配。
- 环境：独占 PG 容器名 `r654-pg`，仅运行时经 `DATABASE_URL` 注入占位连接串（`postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/postgres`，回环+占位口令，trust 忽略）；仓库内 0 真值，canary 均为 `R654_*` 占位。
- RED/GREEN：GREEN 基线 3 passed / EXIT 0 → 写真父 `90a62e69d` 的 lib.rs 覆盖（revision `3d56e850…`）→ RED 1 passed / 2 failed / EXIT 101（(a) 缺 enabled 断言失败、(b) 源码守卫失败，(c) 前端探针独立通过）→ 恢复修复版（revision `e04cb2fd…`）→ GREEN2 3 passed / EXIT 0。HEAD 全程 `90a62e69d` 未变。

## 五、三 verify 与 Fail Loud 披露

- V1 定点契约：`cargo test -p program_center --test r654_agent_list_enabled_contract -- --test-threads=1` → 3 passed / 0 failed / EXIT 0。
- V2 包级：`cargo test -p program_center -- --test-threads=1` → 310 passed / 12 failed / EXIT 101。12 处失败均为写域外 scratch 缺表基线（E42P01：relation `x_program_invoke`/`auth_person`/`auth_role`/`x_program_collect`/`x_program_module` does not exist，分布于 invoke_token_tests、security_gate_tests_idor_b3、tests_u2），非本次引入；Fail Loud 据实披露，未静默跳过，不计为通过。
- V3 fmt+clippy：`rustfmt --check`（lib.rs 与契约均 0）、`cargo fmt -p program_center -- --check` EXIT 0、`cargo clippy -p program_center --all-targets -- -D warnings` EXIT 0。首跑 clippy EXIT 101，唯一错误为契约 `clippy::cmp_owned`（`v["id"] == Value::from(...)`），改为 `v["id"] == AGENT_ON`/`AGENT_OFF` 并 rustfmt 后清零，V1 复跑仍 3 passed。
- GUI 未跑（无浏览器凭据），据实披露；以前端表达式真执行探针 + 后端 oneshot 直调探针替代，覆盖同一判据与数据形状。

## 六、三 SHA 与复算口径

- libSha（源码）：`e04cb2fd2c8000a3395ede1268aac7006d2fbbb8103a52a79c4f62725d878f1d`，为修复后 `oa4rust/backend/crates/program_center/src/lib.rs` 的 ops_stat revision。
- runnerSha（契约）：`e872e70f9ace9650fd47578bffba957ccabe8f38ce51cad5529522f893773307`，为 `crates/program_center/tests/r654_agent_list_enabled_contract.rs` rustfmt+cmp_owned 修正后的 ops_stat revision；据 meta 分列，非文档可复算项。
- docSha（本文档）：口径 = 提交版 `oa4rust/backend/docs/audits/oa4rust-r654-agent-list-enabled-fix.md` 的 ops_stat revision。因文档无法写入自身 SHA（自引用悖论），创建版与提交版字节一致（不含自身 SHA 行），以提交版 revision 为准。
- 脱敏：连接串/身份/canary 全部占位（`<TEST_HOST>`/`<PORT>`/`<USER>`/`<PASS>`/`r654-agent-on`/`r654-agent-off`/`R654_*`），无真实域名/IP/口令/私钥/个人路径入库，LEAK=0。
