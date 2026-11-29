# R647a RoleManager 删除后即时全表清空 P2 真修复

## 结论

RoleManager 管理页每次删除任一角色后，前端即时把角色表整表清空（视觉误导），刷新页面恢复。缺陷根因是 RoleManager.vue:174 的过滤谓词 "x.flag !== r.flag" 未像同函数 :173 删除 URI 那样用 "r.flag || r.id" 兜底；后端 role_list 返回的行只有 id/name/description，无 flag 键，导致每行 x.flag 都是 undefined，"undefined !== undefined" 恒为 false。修复为单行："(x.flag || x.id) !== (r.flag || r.id)"。判级沿用 R646b 甄别 P2，不新判级。

## 源码锚点（逐行核实）

- oa4rust/frontend/apps/desktop/src/views/RoleManager.vue:173 "await api.delete(`/api/role/${r.flag || r.id}`)"（已正确兜底，未改）
- oa4rust/frontend/apps/desktop/src/views/RoleManager.vue:174 修复前 "roles.value = roles.value.filter((x) => x.flag !== r.flag)" → 修复后 "roles.value = roles.value.filter((x) => (x.flag || x.id) !== (r.flag || r.id))"（唯一改动）
- oa4rust/frontend/apps/desktop/src/views/RoleManager.vue:25 "{{ r.flag || r.id || "-" }}"、:148 "flag: r.flag || r.id || """、:114 "const flag = r.flag || r.id"（三处同口径兜底，均未改）
- oa4rust/backend/crates/auth/src/lib.rs:925 "SELECT id, name, description FROM auth_role WHERE deleted_at IS NULL LIMIT 50"；:935-939 map 仅 insert id/name/description，无 flag 键
- oa4rust/frontend/apps/desktop/src/main.ts:206-208 path:"role" → name:"RoleManager" → import("./views/RoleManager.vue")，管理页可达

## 真测试方法

契约 oa4rust/frontend/apps/desktop/src/views/RoleManager.delete.contract.test.ts（tracked）：node:fs 读三份源码原文，ts.transpileModule + new Function 从 RoleManager.vue 源码提取 :174 过滤谓词真实执行（非静态文本断言）。extractPredicate 把闭包变量 r 注入为显式参数（避免 "r is not defined" 脚手架误报）。后端形状用三行 uuid-a/uuid-b/uuid-c，仅 id/name/description 无 flag 键，对照 auth/lib.rs 真实 SELECT 列。

## 决定性实测（RED → GREEN）

- 真父旧行（:174 未修复）：vitest 2 failed | 4 passed，EXIT=1；T3/T4 GREEN 臂失败（expected [] to have length 2 but got 0）——正确 RED 形态
- 修复后单行：vitest 6/6 passed，EXIT=0。T1 源码锚点、T2 旧谓词全表清空反向臂、T3 修复谓词删一行剩 2 行、T4 任意被删行只移除该行、T5 删除 URI 兜底守卫生效、T6 路由可达

## 三验证

- V1 定点契约 vitest：6/6 passed，EXIT=0
- V2 desktop "tsc --noEmit"：EXIT=0（.vue 文件为 tsc 盲区，据实披露）
- V3A biome 契约测试文件：EXIT=0（仅 3 条 useTemplate info，无 error）
- V3B biome RoleManager.vue：EXIT=1，Found 1 error + 5 infos；error 为 format 类（Formatter would have printed），diff 全是基线既有行（:106-108 useLiteralKeys、:123/:153/:164/:176 useTemplate），本次唯一改动的 :174 在 diff 中为未改动上下文行（前缀空格），零新增错误。与历史 t328 先例一致（RoleManager.vue biome format error 基线既有），据实 Fail Loud 披露。

## Fail Loud

未跑 GUI 端到端（无浏览器环境），以契约真实执行替代；V2 tsc 不解析 .vue；V3B Vue biome 报基线既有 format error（非本次引入），均为据实披露，未隐藏。

## SHA256 分列（口径另注）

- docSha: d1c9f1a8cd20ca6a095979f41f1147c8e9663464fb2b429ddaef71ac85da07f9
- runnerSha（契约测试文件字节 SHA256，即 ops_stat revision）: 8e70a62096a852db1a8ddace87ab667f85d26bfe50581cbbfd11dd467cb61f9e
- sourceSha（修复后 RoleManager.vue 字节 SHA256）: 7506e2f98efd5c834833d64ebca829731a72b955dc1434bfe6a5ee6485c5f7f8
- 口径：docSha 为本文除 docSha 行外正文按 LF 连接、去尾部换行后 UTF-8 字节的 SHA256，可复算；runnerSha / sourceSha 为文件原始字节 SHA256（ops_stat revision 字段），据 meta 分列。

## 修复方向（本轮已实施）

仅替换 RoleManager.vue:174 一处过滤谓词为 "(x.flag || x.id) !== (r.flag || r.id)"；不改后端、不改 :173/:25/:148/:114、不重构。
