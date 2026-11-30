# R643a jpush device_unbind 身份盲解绑甄别审计

## 结论
- 真父：c66ed07514f84c94ad96cf5bcc11a7455e734604（观察 HEAD 同值；锚点源码真父..HEAD 零 diff）。
- 纯甄别：零源码改动；临时 oneshot 夹具测后即删，仓库 tests 目录零残留。
- 三分判定：可达真缺陷 1 项（P1，认证后凭任意设备名+类型软删他人绑定真落库）；不可达 L1 0 项；正常项 3 类。
- 判级说明：有会话门（匿名 401），不判 P0；但写的是绑定的 deleted_at 软删、真落库且受害者不易察觉，与同文件兄弟端点的 require_owner 归属门明确矛盾，属认证后跨人越权写，与 R641a 档位一致判 P1。减级因素（需会话+知设备名/类型、软删可重新注册恢复）据实披露，但不降至 P2：端点可被遍历批量解绑且无审计。

## 立项范围与机制锚点
- 目标：oa4rust/backend/crates/jpush_assemble_control/src/lib.rs:704-734 device_unbind_deviceName_deviceType。
- :704-708 签名 pool:Extension<Pool> + session:Option<Extension<Session>> + Path((device_name,device_type))。
- :711 require_session(session)? 仅验会话存在、丢弃身份，无属主/admin 校验。
- :715 SQL：UPDATE x_jpush SET deleted_at = NOW() WHERE title = $1 AND content = $2 AND deleted_at IS NULL——仅按设备名(title)+类型(content)匹配，无 creator/user_id 归属谓词。
- :727-733 返回 ActionResult::success，data 含 deviceName/deviceType/unbound:true。
- schema migrations/032_create_assemble_control_tables.sql:1853-1866 x_jpush 有 creator 列（可归属但本端点不校验）；037_add_deleted_at.sql:169 增 deleted_at TIMESTAMP。
- 兄弟端点（同文件形成对照）：:652-702 device_unbind_new_deviceName_deviceType_pushType；:657-658 注释明言「否则任意登录用户可按设备名解绑他人设备」；:663-670 SELECT creator；:679 shared::middleware::require_owner(&pool,&sess,&owner).await? 正确范本被本端点绕开。
- 门函数：require_owner 于 shared/src/middleware/rbac.rs:582-590——is_admin 先判，再 person_unique.trim().to_lowercase()==owner_id.trim().to_lowercase()，否则 Err(Forbidden)；is_admin 同文件:76-98 查 auth_person+auth_person_role+auth_role name='admin' 且未删未禁用，fail-closed。
- 路由 jpush_assemble_control/src/routes.rs:102-105 DELETE /api/jpush_assemble_control/device/unbind/{deviceName}/{deviceType}；主路由 backend/src/lib.rs:170 .merge(jpush_assemble_control::router(pool.clone())) 真实挂载。
- 前端 JPushApp.vue:198-202 deviceUnbind 分支：:202 api.delete('/api/jpush_assemble_control/device/unbind/${dn}/${dt}')——真实 UI 入口。
- 台账避重：backend/docs 中 device_unbind/jpush 相关命中多为不同维度（round2.md:95 device_create userId、round4.md:643 新解绑端点已修归属门、:955 本端点仅收「无会话401」档属实但无归属门、r608c 字段错配、r615a/r616a/r625a/r626a 为 jpush_core_entity 不同 crate）。round4.md:955 已记「无会话收口」但未覆盖跨人软删，本条有增量价值，非重复。

## 决定性 oneshot 真测（独占临时 PG，DATABASE_URL 由环境变量注入）
- 夹具 crates/jpush_assemble_control/tests/r643a_jpush_device_unbind_idor_audit.rs；cargo test -p jpush_assemble_control --test r643a_jpush_device_unbind_idor_audit -- --nocapture：exit 0，2 passed / 0 failed。
- 臂1 alice 凭 bob 设备名+类型解绑：success（type=success, unbound=true）；DB 回读 x_jpush.deleted_at 非空（R643A_ARM1_DB_SOFT_DELETED=1）——跨人软删真落库坐实。
- 臂2 同一 alice 经兄弟端点（带 require_owner）读/解绑 bob 设备：Err(Forbidden)（测试前重建被臂1软删的绑定以令兄弟门可取 owner）——写端点 success 而兄弟门 403，门不一致坐实。
- 臂3 本人（bob）自解绑：success；臂4 admin 跨人解绑：success（正常臂未破坏）。
- 臂5 无会话直调：Err(Unauthorized)；反臂 自建 SecurityState + router.layer(auth_middleware) + oneshot 裸 DELETE → 401。
- 源码守卫：目标端点含会话存在门+软删主体、无 require_owner/creator 归属谓词；兄弟归属门在（SOURCE_GUARD target_no_owner_gate=1 sibling_gate_present=1）。

## 三分裁决
- 可达真缺陷 1（P1）：device_unbind 仅验会话存在、无设备属主/admin 门，任何认证用户凭已知设备名+类型即可软删他人绑定并真实落库；与兄弟端点 require_owner 门矛盾，前端真实可达。
- 不可达 L1 0：无死代码误报，锚点经真测可达。
- 正常 3 类：匿名 401 门、本人/admin 解绑正常、兄弟端点归属门未被改动。

## Fail Loud / 脱敏 / SHA
- 未跳过任何步骤；夹具首轮编译错（.route 链尾随逗号）与 ARM2 兄弟门首轮失败（臂1已软删致 owner 查不到）均已修正重跑，2 passed；非业务失败。
- 0 真值：连接信息用 <TEST_HOST>:<PORT> 占位，无密钥/真实域名/IP/个人路径入库。
- runnerSha=2d81717d3931fee1e02b19adf04523d7b5a07309f930cce5e09325e22abae347（sha256(JSON.stringify(meta))）。
- 文件字节 sha256：夹具=b7a0e3213e80c0ae4d8c885bd484ecdeb2a36f16916bd0d9e14a5d1db35857a1、oneshot.log=a5e1d34bc59963af7c957e10664eeb3d15fb852c7c525ab60fae8a99cb1bd77a。
- 证据目录 oa4rust/test-results/r643a-jpush/（.gitignore:28 已忽略）。

## 修复方向（不在本次范围）
- device_unbind 在首个 DB 写前查 SELECT creator FROM x_jpush WHERE title=$1 AND content=$2 AND deleted_at IS NULL LIMIT 1，行不存在→NotFound，存在→require_owner(pool,&session,&creator)（admin/本人放行，他人 403）；UPDATE 必须带同一归属谓词，防 TOCTOU。
