# R651c ProgramCenter Agent 启停状态恒错配甄别（P2，零源码改）

## 一、结论

ProgramCenter 的 Agent 管理列表中，每行「状态」文案恒显「启用」、按钮恒显「禁用」、点击后的 action 恒为 disable——所有 Agent 在主列表都呈启用态，已停用的 Agent 无法通过主列表重新启用。根因是前端以 a.enabled 为判据，而后端 agent_list_all 端点返回的六键行对象根本没有 enable/enabled 键（只有单 get 端点返回 bool 型 enable），a.enabled 恒为 undefined，undefined!==false 恒真。生产可达、影响启停操作本身，但存在 prompt 输入 flag 的旁路可正确启用，且无越权与写库损坏，判 P2。零源码改，仅本审计文档。

## 二、源码锚点（逐行独立复核，零改）

- oa4rust/frontend/apps/desktop/src/views/ProgramCenterApp.vue:43 状态 span 依 a.enabled!==false 三元决定 enabled/disabled 类与「启用/禁用」文案；:45 按钮依同一表达式显「禁用/启用」并触发 toggleAgent(a)
- ProgramCenterApp.vue:497-503 loadAgents 请求 GET /api/program_center/agent，agents.value=r.data??[] 无字段补全
- ProgramCenterApp.vue:922-925 toggleAgent 取 action=a.enabled!==false ? disable : enable，请求 GET /api/program_center/agent/${a.flag||a.id}/${action}
- ProgramCenterApp.vue:432 type Agent 声明 enabled?:boolean —— 仅 TypeScript 类型声明，非运行时数据；:441 tab=ref<Tab>('agent') 默认落在 agent tab
- oa4rust/backend/crates/program_center/src/lib.rs:10298 agent_list_all(pool:Extension<Pool>)；:10303 SQL SELECT id,name,flag,description,creator_person,create_time FROM x_program_agent WHERE deleted_at IS NULL ORDER BY create_time DESC
- lib.rs:10313-10323 map 只产 id/name/flag/description/creatorPerson/createTime 六键，无 enable/enabled；:10328 legacy_success(Value::Array(data),count,0)
- lib.rs:10377 u3_agent_get_flag 单 get 端点：:10384 SELECT 含 enable，:10398 row.get::<_, bool>("enable") 返回布尔键
- 真写库族 lib.rs:10434/:10444 u3_agent_set_enable 执行 UPDATE x_program_agent SET enable=$2；:10459/:10464 u3_agent_flag_disable 调 set_enable(false)；:10469/:10474 u3_agent_flag_enable 调 set_enable(true)
- 误报族 lib.rs:527 agent_flag_disable / :569 agent_flag_enable 只 SELECT id,name,flag,creator,create_time，不改库（O26 类误报，与真写库族区分）
- 路由 oa4rust/backend/crates/program_center/src/routes.rs:553 .route(/api/program_center/agent, get(agent_list_all))；:587/:588 disable/enable；main.ts:170-173 path program / name ProgramCenterApp / component import，admin 生产可达

## 三、权威值域与旁路

后端权威事实（oneshot 真执行实测，见「六」）：主列表 agent_list_all 返回行恰为六键、无 enable/enabled；单 get u3_agent_get_flag 返回 enable=false；真写库族确实 UPDATE enable。前端 a.enabled 的取值来源在主列表路径上不存在，恒 undefined。旁路：ProgramCenterApp.vue:219/:220 按钮 pcU6('agentDisable'/'agentEnable')，:1795-1797 实现以 prompt 输入 flag 真调 /{flag}/enable——此路径可正确启用停用 Agent，是本次不判 P1 的关键依据。

## 四、台账避重

docs/ops/current-state.md:5712 为 R651 立项行，未含 ProgramCenter enabled 专项；审计目录 oa4rust/backend/docs/audits grep ProgramCenter/enable/enabled/agent_list_all 零命中。R338/R394/R414/R415/R433 等 ProgramCenter 相关条目集中于死按钮/写误报/信封维度，与本项（列表端值域缺 enable）正交，从未专项甄别，避重成立。

## 五、真测试方法（双探针真实执行，非静态文本断言）

（1）前端 vitest 探针 oa4rust/test-results/r651c-frontend-probe.test.ts（gitignored，.gitignore:28）：ts.transpileModule 转译后 new Function 真实执行从 ProgramCenterApp.vue 提取的 :43 状态三元、:45 按钮三元、:922 toggleAgent action 三元三处表达式。8 用例全 passed（EXIT=0）：T1 提取可执行；T2 喂后端六键形状→状态恒启用/按钮恒禁用/action 恒 disable；T3 不同行恒同；T4 对照 enabled:false 正确；T5 对照 enabled:true 正确；T6 后端 list 六键无 enable 而单 get 有 bool enable；T7 旁路 pcU6 agentEnable 存在；T8 生产可达（默认 tab + main 路由 + routes.rs 注册）。
（2）后端 oneshot 集成测试 oa4rust/backend/crates/program_center/tests/r651c_probe.rs（临时，跑完删除）：独占 PG scratch 库直调 agent_list_all(Extension(pool)) 与 u3_agent_get_flag(Extension,Path)，Cargo test 真执行 1 passed（EXIT=0）：实测两行返回恰六键无 enable/enabled、单 get 返回 enable=false，并断言源码段无/有 enable 键及真写库族存在。日志落 gitignored 目录。

## 六、决定性实测

后端 oneshot 真输出：R651C_LIST_ROWS=[{"createTime":"2026-01-02",...,"enable"无}] 两行六键；R651C_GET_ROW 含 "enable":false。前端探针在后端真实形状下三处表达式恒给出错配结果，对照喂 enabled:false/true 则正确——证明缺陷在列表端值域映射，而非函数逻辑本身。

## 七、判级三分

P2：核心管理页每行状态/按钮/action 恒错，主列表无法直接重新启用已停用 Agent，属启停操作本身失真，非纯展示。不升 P1：:219/:220 prompt 旁路可正确启用，无越权、无写库损坏、无数据泄露。不降 P3：条件恒真、非偶发、无默认回退绕过（a.enabled 主列表路径恒 undefined）。对齐 R266/R648a 同性质值域错配按 P2。

## 八、Fail Loud

未跑 GUI 端到端（无浏览器凭据），以前端表达式真实执行 + 后端 oneshot 直调 handler 双探针替代。编译期曾两处 Rust 字符串双引号嵌套与两处 JS 风格 println 拼接导致 EXIT=101，均改用 raw string 与 {} 占位符后 GREEN，据实记录。本次为验证型零源码改，未实施修复。临时探针与日志落 gitignored 目录并清理，独占 PG 容器用后即删。

## 九、SHA256 分列（口径另注）

- docSha: f2fdf38916bfa5e2b1c3dae3a22f0ebd190ad256f10b925a4b1e9498cef67a0e
- runnerSha（前端探针源字节 SHA256，据 meta）: ce3084eef837c62133ba42de00d0d7020969f1befd644713c94c64b6d8919836
- runnerSha（后端探针源字节 SHA256，据 meta）: eed57d19fe8b4767b0206b30cadeb34bf44dd0538f568a678b0c834559953c38
- 口径：docSha 为本文除 docSha 行外正文按 LF 连接、去尾部换行后 UTF-8 字节 SHA256，可复算；两条 runnerSha 为各自探针文件原始字节 SHA256，据 meta 分列，不可由文档复算，据实说明。
- 佐证 SHA：ProgramCenterApp.vue=19c0a36ca60e336c08dcf53d900738b2922b048e260d37fb0f4c2ca46695261e；program_center/lib.rs=3d56e8503feb015a0bb1396c8580c4092c5ad5c0eca09d3b96220a2e1205d048；main.ts=e0019e870c2a6b47ed9c3505e8acdfbefff3807ddfe04bb8bc25d76ba02ea3f0；前端探针日志=40bcd0bea28fc35c81e62cc6613066d72dafe5cc3015a23aa07890dad7c9a8e6；后端探针日志=a5b7f7aba692b63147cba32b8f2eb16ffe4299dd96d3ba57031d3c7b2470e1a9

## 十、修复方向（不在本轮实施）

方案一（推荐）：agent_list_all 的 map 补返 enable 布尔键（与单 get u3_agent_get_flag 同字段），前端 a.enabled 自然生效；方案二：前端 loadAgents 后对每行按单 get 或批量端点补全 enabled。需队长据数据面裁决，本次不改码。