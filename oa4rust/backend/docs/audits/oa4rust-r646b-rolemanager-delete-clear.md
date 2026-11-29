# R646b RoleManager 删除后即时全表清空甄别（P2，零源码改）

## 一、结论

- 判定：真实缺陷，三分判 **P2**（核心管理页每次删除后即时全表清空，属视觉误导；但删除真实成功、刷新恢复、非数据丢失、不阻断写链，故低于 P1、明显高于 P3）。
- 缺陷：前端 RoleManager.vue:174 `roles.value = roles.value.filter((x) => x.flag !== r.flag)` 漏 `r.id` 兜底，而后端 role_list 返回的行只有 id/name/description 三键、无 flag 键，故每行 `x.flag === undefined`、被删行 `r.flag === undefined`，谓词 `undefined !== undefined` 恒 false，filter 剔除全部行 → roles 置空 → 页面瞬时变「无角色」空态。
- 本轮性质：verification 甄别，**零源码改**，只新增本文档。

## 二、立项性质与范围

- 任务：t353 / R646b，attempt_id=f585bbc0-1a28-45ba-8e43-b6245564e1be。
- 真父基线 HEAD=03af0845145639f9273d4268c59b5b9eba2a7aed；侦察期间他人并发提交推进至 bb2d83d0b558acc753bb366d731d84b1511ce342，属正常工作树波动。
- 台账避重：docs/ops/current-state.md:4871（R334 立项，RoleManager PUT/POST/DELETE 写端点只读审计）与 :4874-4883（R335 编辑角色 P1 修复，改 editRole flag 兜底）只覆盖「DELETE 200 + 刷新后目标行消失的闭环」与 editRole/onSave 修复，**从未检查删除后未刷新的即时列表态**；全库零本缺陷专项甄别，避重成立。
- 写域：仅 oa4rust/backend/docs/audits/oa4rust-r646b-rolemanager-delete-clear.md 一个文件；前端/后端源码、其他页、契约、DDL 均不动。

## 三、机制锚点（逐行核实，零改）

- 前端 oa4rust/frontend/apps/desktop/src/views/RoleManager.vue：
  - :23 `v-for="r in roles" :key="r.flag"`；:25 `{{ r.flag || r.id || "-" }}`（显示有兜底）；:29 删除按钮 `@click="deleteRole(r)"`。
  - :137 `roles.value = r.data ?? []`：列表原样承接后端 data，不补充 flag 字段。
  - :148 editRole `form.value = { ..., flag: r.flag || r.id || '', ... }`（编辑有兜底，R335 已修）；:113-114 showRoleMembers `const flag = r.flag || r.id`（成员查询有兜底）。
  - :170-178 deleteRole：:171 confirmMsg 确认；:173 调用 api.delete 传参 /api/role/ + (r.flag || r.id)（删除 URI 有兜底，请求成功）；:174 缺陷行 filter 仅比 `x.flag !== r.flag`（无兜底）；:175-177 catch toast.error。
  - :180 挂载即 `loadRoles()`，刷新可恢复列表。
- 后端 oa4rust/backend/crates/auth/src/lib.rs：
  - :921 `pub async fn role_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError>`；:925 SQL `SELECT id, name, description FROM auth_role WHERE deleted_at IS NULL LIMIT 50`。
  - :931-942 map 只插入 id(:935)/name(:936)/description(:937-939) 三键，**从不返回 flag**；:945 legacy_success。
  - :1099 挂 `/api/authentication/role/list`（前端 :136 请求的真实路由）。
- 删除真实生效 oa4rust/backend/crates/organization_assemble_control/src/u2_org.rs：
  - :976 role_delete(pool, session, Path(flag))；:981 require_admin；:985-986 `SELECT id FROM {ROLE_TABLE} WHERE (id = $1 OR name = $1)`（按 id OR name 定位，故前端传 uuid 可命中）；:996-1000 事务软删 auth_role deleted_at=NOW()；:1001 DELETE auth_person_role；:1004 commit；:1005-1009 ok 返回 id。
- 消费链 oa4rust/frontend/apps/desktop/src/main.ts：
  - :206-209 `{ path:'role', name:'RoleManager', component:()=>import('./views/RoleManager.vue'), meta:{title:'角色管理'} }`；:530 `{ path:'role', redirect:'/app/admin/role' }`。列表与删除按钮真可达，非死代码。

## 四、真测试方法

- 探针 oa4rust/test-results/r646b-probe.test.ts（gitignored，.gitignore:28），vitest + typescript.transpileModule + new Function **真实执行**从源码提取的 :174 过滤谓词，非静态文本断言。
- 6 用例：T1 源码锚点；T2 后端形状行 `{id,name,description}`（无 flag）喂真实谓词，删除任一行 → 全表清空；T3 对照把谓词改为 `(x.flag||x.id)!==(r.flag||r.id)` → 只移除被删行；T4 role_list 返回无 flag 键读码实证；T5 删除 URI 兜底 + 后端按 id 解析守卫；T6 路由可达。
- 未跑物理 GUI / 未做 tsc --noEmit（对 .vue 为盲区），以源码表达式真实执行替代，据实披露。

## 五、决定性实测

| 用例 | 断言 | 结果 |
|---|---|---|
| T1 | :174 为 `filter((x) => x.flag !== r.flag)`；:173/:25/:148 有 `r.flag || r.id` 兜底 | PASS |
| T2 | 后端形状 3 行，删第 2 行 → `after=[]` | PASS |
| T3 | 对照兜底谓词 → `after=[uuid-a, uuid-c]` | PASS |
| T4 | role_list SELECT 无 flag、map 无 flag 键 | PASS |
| T5 | 删除 URI 兜底 + find_sql 含 `id = $1 OR name = $1` + require_admin | PASS |
| T6 | main.ts 含 RoleManager + /app/admin/role | PASS |

- vitest：`npx vitest run test-results/r646b-probe.test.ts` → 1 file / 6 tests passed，EXIT=0。日志 oa4rust/test-results/r646b-probe.log。

## 六、Fail Loud

- 判级据实：删除请求真实成功（DELETE 链完整）、刷新 loadRoles 后仅少被删行、非凭据泄露、无落库写、不阻断其他管理操作，故不判 P1；但每次删除后列表瞬时全清属核心管理页显著视觉误导、错配确定可复现，故不判 P3。
- 未跑物理真机浏览器与 tsc --noEmit（.vue 盲区），以 ts.transpileModule + new Function 真实执行表达式替代，据实披露。
- 本轮零源码改，仅甄别；修复方向写入下节但不实施。

## 七、SHA256 分列

- docSha（本文档除 docSha 行外正文按 LF 连接、去尾部换行后 sha256，可复算）：9bce8bf2ab56b190e526e21cc78cb2185e4f3ba8acb5de448bc5adf3768924a3
- runnerSha（探针源全文 sha256，据 meta 分列，不可由文档复算）：3b1e4432ffa7b4f934fdffce78616db4ab980c21ed07543132ee01abaefcf2e2
- 日志 sha256：966feb9be48944e3cd196a0486a191c15f6337b2f9a2119194d637d619d563c3
- 源码 sha256：RoleManager.vue=63074f3029a51decb70ade7cc151daf98eb8d284aa8f68ba316919ac2f7b9824；auth/lib.rs=f1073b8cba75a2f8f9dbeb1211cba17248dc660332088b4e06031b8930080e8b；u2_org.rs=5296a22a1828b1d937017bf635924eda542d8c149850beda030ba5c6d72ef2d4；main.ts=e0019e870c2a6b47ed9c3505e8acdfbefff3807ddfe04bb8bc25d76ba02ea3f0

## 八、修复方向（建议，不在本轮实施）

- 最小前端修复：RoleManager.vue:174 改为 `roles.value = roles.value.filter((x) => (x.flag || x.id) !== (r.flag || r.id))`，与 :173 删除 URI、:25 显示、:148 编辑、:114 成员的兜底口径统一。改后 T3 对照用例即为期望行为。
- 不在本轮范围：后端 role_list / 其他页 / DDL / 契约文件均不动；待队长据实裁决是否立项真修复。

## 九、脱敏声明

- 全文 0 真值：无域名、IP、主机名、SSH 端口、口令、token、私钥路径、个人目录；测试夹具与日志留在 gitignored 目录。