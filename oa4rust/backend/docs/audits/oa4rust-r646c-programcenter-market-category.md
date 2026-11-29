# R646c ProgramCenter 市场分类筛选恒空 甄别报告

- 任务：t354 / R646c（验证型甄别，零源码改）
- 判级：**P3**（存在默认回退的辅助筛选功能失效，无数据损害）
- 审计对象：前端 `oa4rust/frontend/apps/desktop/src/views/ProgramCenterApp.vue`、后端 `oa4rust/backend/crates/program_center/src/lib.rs`（均只读，未改）
- 日期：2026-11-29（Asia/Shanghai）

## 一、缺陷摘要

ProgramCenter 市场 tab 的分类筛选按钮（`filterCat(cat)`）点任意分类后，市场列表 100% 清空并显示「暂无市场数据」。根因是前端在本地用 `(m as any).category === cat` 过滤市场行，而后端返回的市场对象根本没有 `category` 键（真实分类列是 `entity`），于是 `undefined === 字符串` 恒为 false，markets 数组被过滤为空。后端其实已提供按分类（entity）过滤的端点，但前端未调用。

## 二、锚点（逐行核实）

### 前端缺陷行

- `ProgramCenterApp.vue:2354` `function filterCat(cat: string) {`
- `ProgramCenterApp.vue:2355` `marketCat.value = cat`
- `ProgramCenterApp.vue:2356-2357` `if (!cat) { loadMarket() }`（空分类回退，拉全量）
- `ProgramCenterApp.vue:2359` `markets.value = markets.value.filter((m) => (m as any).category === cat)` ← 缺陷行
- `ProgramCenterApp.vue:112` 「全部」按钮 `@click="filterCat('')"`；`ProgramCenterApp.vue:113` `v-for c in marketCats` 分类按钮 `@click="filterCat(c)"`
- `ProgramCenterApp.vue:117` 空态 `v-if="markets.length===0"` 显示「暂无市场数据」
- `ProgramCenterApp.vue:436` `type Market = { id?; name?; title?; desc? }` —— 不含 `category`（对照 :437 Invoke 含 category）
- 分类来源 `ProgramCenterApp.vue:1272-1278` `loadMarketCats()`：`api.get('/api/program_center/market/list/category')`，取值 `c?.category ?? c?.name`，后端无 category 键时取 name。
- 市场行 `ProgramCenterApp.vue:896-908` `loadMarket()` 用 `api.post('/api/program_center/market/list/paging/1/size/20', {})`，赋值 `r.data?.list ?? r.data ?? []`。

### 后端字段实证

- `program_center/src/lib.rs:11755` `u3_market_list_paged(pool, page, size, category: Option<&str>)`
- `lib.rs:11767-11769` 分类分支 SQL：`SELECT id, name, entity, creator, create_time FROM x_program_module WHERE entity = $1 AND deleted_at IS NULL ...`（按 entity 过滤）
- `lib.rs:11776-11778` 全量分支同 SELECT 无 entity 谓词
- `lib.rs:11789-11793` map 生成 `id/name/entity/creator/createTime` 五键，**无 category 键**，真实分类列是 `entity`。
- 后端按分类过滤端点确实存在且可达：`lib.rs:11817-11821` `u3_market_list_paging_category` 调 `u3_market_list_paged(&pool, page, size, Some(category.trim()))`；`routes.rs:646` 注册 `GET /api/program_center/market/list/paging/{page}/size/{size}/category/{category}`。前端 filterCat 未调用，而是本地用不存在的 category 字段过滤。

### 消费链与台账避重

- `main.ts:170-172` program 路由加载 `ProgramCenterApp.vue`；:518 redirect。视图 `tab==='market'`（:110）经 :916 `switchTab('market') → loadMarket` 可达，分类 chip 真渲染，非死代码。
- `docs/ops/current-state.md` 对 `filterCat / 市场分类 / market/list/category / ProgramCenter 分类 / 暂无市场数据` grep 零命中；队长所称唯一命中 :5282 R443 B5 为视觉统一、不同维度。本缺陷从未被专项甄别。

## 三、真测试证据（真实执行，非静态文本断言）

**环境诚实披露（Fail Loud）**：任务建议 vitest + jsdom + `ts.transpileModule`；本工作树 workspace 根 `package.json` 仅有 `@playwright/test`，`apps/desktop/package.json` 无 vitest/jsdom/test 脚本，`node_modules` 未安装（typescript/vitest/jsdom 均不可 require）。故改用 **Node v24 + new Function 真实执行**：脚本从源文件逐字读取 `ProgramCenterApp.vue:2359`，正则提取过滤回调表达式，剥离 TS 的 `as any` 后编译为可执行谓词并喂入后端形状的市场行；同时对后端 map / 端点做源码守卫读码。这是对 GUI 端到端的等价替代，**未跑 GUI**，只坐实 handler/表达式层缺陷 + 源码结构，特此据实说明。

执行结果（`node .r646c-contract.cjs`，EXIT=0，ALL_R646C_ARMS_PASS）：

- `EXPR_FROM_SOURCE=m.category === cat`（从源码 :2359 实际派生）
- ARM1 backend rows lack category: PASS（后端行确实无 category 键）
- ARM2 filter by category empties all: PASS len=0（点分类 cat=tool，真实执行源码谓词，结果恒空 —— 缺陷坐实）
- ARM3 control filter by entity: PASS len=2（若按真实 entity 过滤应得 2 条，证明数据本身可正确分类，缺陷纯因字段错配）
- ARM4 empty-cat fallback restores all: PASS len=3（空分类走 loadMarket 回退恢复全量）
- ARM5 backend entity-filter endpoint exists: PASS（后端按 entity 分类过滤端点存在）

判据以测试输出 PASS/FAILED 为准，非仅 tail 退出码：五臂全 PASS，核心 ARM2 len=0 与 ARM3 len=2 的对比决定性证明「任意分类恒空、根因为 category/entity 字段错配」。

## 四、根因分析

后端 `u3_market_list_paged` 的 map 输出字段名为 `entity`（对应数据库真实分类列），前端 `Market` 类型与 `filterCat` 却按 `category` 读取。分类 chip 的值来自 `loadMarketCats` 中 `c?.category ?? c?.name` 的回退（因后端无 category 键实际取 name），而市场行同样无 category 键，导致 `m.category` 恒 `undefined`。两处字段契约不一致 + 前端未使用后端的 entity 分类端点，共同造成分类筛选恒空。

## 五、判级三分（据实，不硬凑、不预支）

- **P0（安全/越权/全局不可用）**：否。纯前端本地过滤，无越权、无数据泄露、无写库、服务与全局功能不受影响。
- **P1（核心功能完全失效且无回退/大面积影响）**：否。分类筛选是市场页的辅助筛选增强，非核心路径；核心市场列表（初始加载与「全部」按钮）正常；且存在即时可用的默认回退。
- **P2（主要功能受损、有可用 workaround 或局部影响）**：否。受影响的是辅助筛选而非主要功能，用户点「全部」一击即可完整恢复查看所有市场，体验损失有限。
- **P3（轻微/边缘/纯展示值域错配/有默认回退）**：**是**。分类筛选 100% 失效，但 (1) 有默认回退——点「全部」立即 `loadMarket()` 恢复全量；(2) 无数据损害——纯本地 filter，不写库不改数据；(3) 核心市场列表正常；(4) 仅辅助筛选功能受影响；(5) 后端正确能力齐备（endpoint 已存在）。符合「有默认回退的辅助功能失效」P3 定义。

**结论：P3**。队长侦察初判 P3，经独立真测试与逐行核实属实，不升级不降级。

## 六、行为现状与修复建议（本轮零源码改，仅建议）

- 现状行为：点任意分类 → `markets.value = []` → 显示「暂无市场数据」；点「全部」→ 恢复全量。
- 建议修复（供后续 implementation 轮，本轮不改）：`filterCat` 改为调用后端 `GET /api/program_center/market/list/paging/{page}/size/{size}/category/{category}`（按 entity 过滤），或本地改按 `(m as any).entity === cat` 过滤；并统一 `Market` 类型字段。
- 本轮**未改变任何运行时行为**；上述为缺陷现状与建议，非已完成修复。

## 七、SHA 与口径

- **docSha**：本文档全文 SHA-256。计算口径 = 文件字节流 sha256（等同 git blob sha256）。因文档正文自引用哈希无法完全自洽，最终值以提交后文件 revision 为准，见任务报告 output。
- **runnerSha**：真测试脚本 `.r646c-contract.cjs` 全文 SHA-256 = `179daaa3c6a6b3706649f3a9a0e05963c663d553fe2da0311d18bc2856436c7c`（据 meta 分列）。该脚本为临时夹具，用后即删、不入库，故 docSha 不可由仓库内文件复算 runner 脚本，据实说明。
- 审计对象前端 `ProgramCenterApp.vue` 与后端 `lib.rs` 均只读未改。

## 八、脱敏声明

本文档无真实域名 / IP / 主机名 / 口令 / token / 私钥 / 个人路径；连接与测试均为本地回环占位（占位符 `<TEST_HOST>`，本轮未涉及外部连接）。已用 grep 扫描确认 LEAK=0。
