# R643c PortalApp 角标字段值域错配甄别（验证型，零源码改动）

- 立项：t343（page-core，verification），attempt c154c21d，队长自动派发；真父 HEAD=c66ed07514f84c94ad96cf5bcc11a7455e734604。
- 性质：只读甄别，全程零源码改动；唯一产物为本审计文档。

## 一、结论

判 **P3**（展示失真，可复现、确定，但不阻断核心写链、无权限/越权、无落库写入）。

依据：门户演示详情页 `门户「name」· 角标 mark · 文件「fName」` 拼串中，角标 `mark` 恒显破折号，属确定性字段值域错配；但该页为纯展示端点，无写操作、无权限绕过、无数据泄露，且不影响门户 CRUD 主链。与 R640b（ConfigDesigner flag 值域错配 P3）、R634c（SearchApp 分类 tab 值域错配 P3）同型先例对齐，不臆造升级。

## 二、机制锚点（逐行，零改）

前端 `oa4rust/frontend/apps/desktop/src/views/PortalApp.vue`：
- :169-173 三路由 `Promise.all`，角标请求 `:171 /api/portal/assemble/surface/portal/corner/mark/{flag}`。
- :175 `const mark = (corner as any)?.data?.corner_mark ?? '—'` —— 读 snake_case 键 `corner_mark`。
- :174 `detail.data?.name ?? flag` / :176 `file.data?.name ?? '—'` —— 兄弟取值同层级、键名正确，唯独角标键错配。
- :177 拼串 `门户「${name}」· 角标 ${mark} · 文件「${fName}」` 消费 mark。

后端 `oa4rust/backend/crates/portal_assemble_surface/src/lib.rs`：
- :607 / :644 两条路由均注册 `portal_flag_corner_mark`，非死代码。
- :2122-2151 `portal_flag_corner_mark` 产出 `data` 对象。
- :2130 SQL `SELECT id, corner_mark FROM x_portal WHERE flag = $1 AND deleted_at IS NULL` 只取两列。
- :2139 `data["id"]`；:2141 `data["cornerMark"]` —— 后端已主动改为 camelCase 键，值取 `row.get("corner_mark")`（:2143）。
- 业务 `data` 对象键集 = {id, cornerMark}，无 `corner_mark` 键。

值域交集：前端读 `corner_mark` ∩ 后端出 `{id, cornerMark}` = ∅ → `?.corner_mark` 恒 `undefined` → `?? '—'` 恒命中。

全前端检索 `cornerMark|corner_mark` 仅 :155 注释与 :175 消费两处，无任何回填/改写路径。路由 `main.ts:134-136` `portal`→`PortalApp` admin 可达。

## 三、台账避重

`docs/ops/current-state.md` 命中 PortalApp 的 R338（4900-4903 死按钮 P1）/R394（5148-5150 写误报）/R414-R415（5213-5219 写信封）/R433/R435/R437，均围绕死按钮/写误报/静默吞错；R340/R346/R347（4915-4918/4959-4967）是双层信封维度，正交。零 `corner_mark` 值域错配专项，无重复。

## 四、真测试方法

探针 `oa4rust/test-results/r643c-probe.test.ts`（gitignored，`.gitignore:28`）用 `vitest` + `typescript.transpileModule` + `new Function` 真实执行从源码 :175/:174/:176 提取的表达式，不模拟、不重写逻辑：
- 喂后端真实形状 `{data:{id,cornerMark:'新品'}}` → 坐实 mark 恒 `—`。
- 对照喂 `{data:{id,corner_mark:'新品'}}` → 坐实正确显示 `新品`（证明仅键名错配）。
- 兄弟 :174/:176 喂 `{data:{name}}` → 正确显示（证明同层级键名本来就对）。
- 源码守卫：后端出 `cornerMark.to_string()`、无 `corner_mark.to_string()`；前端 :175 读 `corner_mark` 且带 `??`；main.ts 注册 portal→PortalApp。

结果：6/6 passed，EXIT 0。

## 五、决定性实测

| 用例 | 输入 | 期望/实测 | 结论 |
|---|---|---|---|
| T2 后端真实形状 | `{id,cornerMark:'新品'}` | `—` | 恒显破折号坐实 |
| T3 对照正确键 | `{id,corner_mark:'新品'}` | `新品` | 仅键名错配 |
| T4 兄弟取值 | `{data:{name}}` | 门户A/文件A | 兄弟键名正确 |
| T5 后端键名守卫 | lib.rs 源码 | 出 cornerMark | 值域无交集 |
| T6 路由可达 | main.ts 源码 | portal→PortalApp | 非死代码 |

## 六、Fail Loud / 局限

- 未跑真浏览器 GUI；判据来自源码逐行 + 表达式真执行 + 源码守卫，未做端到端 HTTP 实调。
- 破折号默认值 `'—'` 属设计降级展示，非崩溃/异常，故不判更高。
- 无越权、无写库、无凭据泄露，故不判 P2/P1。

## 七、SHA 分列

- docSha(除本行外正文按LF连接、去尾部换行后 sha256)=81770eda560edf9e62112b632622af3634f2e457e1cf1697cddb59e568dc9f8a
- runnerSha(探针源全文 sha256)=07ea3416300ecfce5911ca125217b4702182ec6587d83ede2bc9731e4b8db2f8
- 日志 sha256=02d1347ac663344a2d1c5308735c8690d7fb8e039713293aa505d46c0e2c802b
- 前端 PortalApp.vue sha256=5fe73937ca64a84d493c4c9d9caace8a9deccfc69f9b1c14c425d051d597fa4d
- 后端 lib.rs sha256=1bfb8b6d013873f4efa8256dd86053a7fb3e110b48bdb0b6553e7d3c1aca4431

## 八、修复方向（建议，不在本轮实施）

将 `PortalApp.vue:175` 的 `?.corner_mark` 改为 `?.cornerMark`（与后端输出键对齐），或后端 :2141 保留 `corner_mark` 键；二选一，推荐改前端一行、保持 camelCase 约定。另派 implementation 修复并补契约。
