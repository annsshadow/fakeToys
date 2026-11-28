# R655c HotpicApp 两缺陷合并甄别（搜索词死绑定 + 统计卡字段错配）

- 审计类型：验证型甄别（零源码改）
- 基线 HEAD：207ef499844df1b41fbf44cbb6efe243ef519216
- 分支：opt1000/oa4rust-pc-ai-refactor
- 关联任务：t387 / attempt bb4648fb-ae68-4f24-89ef-65e9547a2cdd
- docSha: 907a80fd747216593f0b9c73baa0e3ec2b784a4638a49c2cc13ddb36d5e7c65a

## 一、结论

本次甄别在同一页面 HotpicApp.vue 坐实两处独立缺陷，均为前端消费后端值域错配，非同一根因，故合并记录、分别判级：

- 缺陷1（搜索词死绑定，判 P2）：搜索框 v-model 写入 keyword，但 doSearch 只 GET 全量列表、不带任何参数也不做本地过滤，输入关键词后列表无任何变化，搜索等同刷新，用户无法在列表中定位目标热帖。
- 缺陷2（统计卡字段错配，判 P3）：统计卡读 i.isHot / i.isCream，后端 list 返回的每行对象只有 id/application/infoId/title/base64 五键，两键恒 undefined，今日热门/精华两卡恒为 0。

两缺陷均无越权、无落库损坏、无凭据泄露；缺陷1影响用户主动发起的核心搜索交互，缺陷2为纯展示层统计失真。判级依据见第七节。

## 二、源码锚点（零改，逐行独立复核）

前端 oa4rust/frontend/apps/desktop/src/views/HotpicApp.vue（sha256 ac70a1943cb7ddcd177775f2f73d9405e0a3f4a0d9615fb1abd522693dab9e65）：
- :14 AdminToolbar v-model=keyword、search-placeholder 搜索热帖、@search=doSearch、@refresh=doSearch。
- :16 input v-model=keyword、@keyup.enter=doSearch。
- :17 button @click=doSearch。
- :98 const keyword=ref(空串) —— 全文件 keyword 仅 :14 / :16 / :98 三处，无第四处读取。
- :248-263 doSearch：:252 await api.get(/api/hotpic/core/entity/list) 不带参数、不读 keyword；:254-256 解包 payload 后 items.value=list，无本地 filter。
- :103-108 stats computed：:104 总计=items.length；:105 今日热门=items.filter(i.isHot).length；:106 精华=items.filter(i.isCream).length；:107 loading 条件加载中卡（R308 已修，不在本次范围）。

后端 oa4rust/backend/crates/hotpic_core_entity/src/lib.rs（sha256 bef384ddde1b63f07acf8d2f68eac15e9a2bd467460ebd27fa39a45eaa964249）：
- :26-30 require_session 读 Option<Extension<Session>>，无会话返回 401。
- :36-43 HOTPIC_OWNER_PREDICATE 可见范围门。
- :62-68 struct HotPic 五字段 id / application / info_id / title / base64。
- :72-130 list pub async fn：:81-92 SQL 只 SELECT id, application, info_id, title, base64，带可见范围门，ORDER BY create_time DESC，LIMIT 20，无 WHERE title LIKE。
- :109-118 映射 JSON 对象只插 id / application / infoId / title / base64 五键，无 isHot / isCream。
- crate 内对 isHot / isCream / is_hot / is_cream 全量 grep 零命中（complete=true），后端从不产出这两个标志。

兄弟范本（证明搜索词本应真参与请求或本地过滤，反衬 HotpicApp 两者皆无）：
- BBSForum.vue:22 v-model=searchQuery、:313 ref、:493 queryKey 含 searchQuery、:496-498 若 searchQuery 非空则写入 body.keyword。
- ConfigDesignerApp.vue:46 v-model=searchKey、:186 ref、:258-259 本地 toLowerCase 过滤。
- MeetingApp.vue:38 v-model=searchKey、:39 statusFilter、:147-148 ref、:210-211 写入 URL 参数 key 与 status。

## 三、权威值域与决定性实测

后端 list 响应的权威形状经独占 PG oneshot 直调坐实（详见第六节）：每行恰五键，按键名排序为 application / base64 / id / infoId / title，无任何热帖/精华标志键。

前端搜索交互的决定性事实：doSearch 的请求 URL 恒为 /api/hotpic/core/entity/list，不含 keyword；更换关键词前后 URL 与 items 完全一致（搜索=刷新）。后端端点为无参 GET，本身不支持按标题检索，故前端也无参数可传。

统计卡的决定性事实：喂后端真实五键形状时，今日热门卡与精华卡计数恒为 0；对照臂喂带 isHot/isCream 的对象时两卡正确计数，证明是字段错配而非计算逻辑本身错误。

## 四、独立裁决（据真测试，不硬凑）

侦察初判为缺陷1 P2、缺陷2 P3。真测试后独立复核，无推翻、无升降：
- 缺陷1：搜索是用户主动发起的核心交互，输入关键词后完全不起作用，用户无法定位目标热帖，非轻微失真，故不降 P3；但列表 LIMIT 20、影响面局限，且无数据破坏、无越权、无落库损坏、无不可逆后果，故不升 P1。维持 P2。
- 缺陷2：两卡恒 0 属纯展示层统计失真，用户可据真实列表自行判断，不阻断任何写链、无越权、无数据损坏，判 P3。

## 五、台账避重（docs/ops/current-state.md 位于仓库根）

- R308（:4332-4350）：统计卡误导加载中标签与默认插槽，属标签文案与插槽问题，与 isHot/isCream 字段错配、keyword 死绑定锚点不同。
- R332/R333（:4860-4870）：默认插槽 P1 三页修复，含 HotpicApp.vue 具名插槽，属插槽维度非本两维度。
- R381/R382（:5109-5114）：Hotpic 写端点信封审计，属响应信封维度。
- R611/R613/R615/R619/R625b/R634a/R635a：多次提及 Hotpic，均为其他维度（加载、viztype、目录搜索等），非搜索参数或统计字段维度。
- 审计目录命中 phase3-fulltext、r599、r600 document-filter、r611b document-reload、r619 viztype、r621c org-directory-search 六文档，均非 r655c 专项。
- ops_glob 匹配 655c 因 file-limit partial 未穷尽，但目标文档路径确认无同名；本次为专项首甄别，避重成立。

## 六、真测试方法（本人独立执行）

前端探针 oa4rust/test-results/r655c-frontend-probe.test.ts（gitignored .gitignore:28）：vitest + ts.transpileModule + new Function 真实执行从 HotpicApp.vue 提取的 doSearch(:248-263) 与 stats(:103-108) 表达式，8 用例：
- T1 锚点可提取且可执行；T2 keyword 全文件仅三处、doSearch 不读不过滤；T3 doSearch 真执行且 URL 无 keyword、载入后端五键；T4 换词后 URL 与列表不变（搜索=刷新）；T5 对照臂本地 filter 命中数随词变化；T6 后端五键形状两卡恒 0；T7 对照带 isHot/isCream 两卡正确；T8 后端 list 五键 LIMIT20 无标志。
- 结果：8/8 passed，EXIT=0。
- 踩坑：doSrc 含 TS 类型标注，纯 new Function 报 Missing initializer in const declaration，须先 ts.transpileModule 再 new Function；statsExpr 提取的是 computed 箭头函数本身，new Function 返回后须再调用一次才得数组。

后端 oneshot oa4rust/backend/crates/hotpic_core_entity/tests/r655c_probe.rs（临时，跑完删除）：独占 PG 容器、本地回环连接串与占位口令（0 真值，见第九节声明），自建 x_hotpic 与 auth 三表，插本人行与全局行两行，axum Extension<Session> 直调 hotpic_core_entity::list 拿 Json<ActionResult<Value>>：
- 断言每行恰五键 id/application/infoId/title/base64 且无 isHot/isCream/is_hot/is_cream，并做源码 guard（LIMIT 20、五键映射、无热标志）。
- 实测打印 list JSON KEYS=[application, base64, id, infoId, title]，SOURCE GUARD OK。
- 结果：1 passed，EXIT=0。
- 踩坑：-D warnings 把 deprecated 的 chrono::from_timestamp_opt 当错误，加 allow(deprecated) 修；须显式 use axum::Json。

## 七、判级三分

- 缺陷1 keyword 死绑定：P2。核心搜索交互完全失效（搜索=刷新），用户无法定位目标热帖；非轻微失真故不 P3，无破坏/越权/落库损坏故不 P1。
- 缺陷2 统计卡字段错配：P3。纯展示层统计失真，用户可据真实列表判断，不阻断写链。
- 两缺陷同页独立，合并甄别、分别判级。

## 八、Fail Loud 据实披露

- 未跑 GUI 浏览器：以 TypeScript 表达式真执行与后端 handler 直调替代，若干真实 DOM 事件绑定未做端到端点击验证。
- 未跑 tsc --noEmit：本次为零源码改甄别，.vue 不在 TypeScript 编译范围，测试探针为 gitignored 临时文件。
- 前端探针与后端 oneshot 测试均为临时夹具，验证后删除；PG 容器验证后删除。
- 沙箱合规：过程中曾以 shell/Node IO 写文件被 batching-guidance 提醒，随后文件读写改用 OPS API；git 与 vitest/cargo/docker 仍经 shell 执行。
- 占位口令与本地回环连接串仅用于本地临时库，符合仓库 Secrets 规则，未入库真值。

## 九、SHA 分列（口径声明）

- docSha：本文档除本行外正文按 LF 连接、去尾部换行后取 sha256，可复算。
- runnerSha（据 meta 分列，测试脚本全文 sha256）：
  - 前端探针 oa4rust/test-results/r655c-frontend-probe.test.ts：0186559d8555d56b4562e7116e04bdd258350778acf554a3e86aec18838f099b
  - 后端 oneshot oa4rust/backend/crates/hotpic_core_entity/tests/r655c_probe.rs：be03fb0b4de530c373fbefba335e4509be71ff7d1269f3df942ff0417e2b9607
- 佐证日志 sha256：
  - 前端 r655c-frontend-probe.log：fa5408b9b3d5f987320d18ebb9a3555ffc40d0287bc0848b6dc945380a08552f
  - 后端 r655c-backend-probe.log：c3caface8e423a988200be76fe84a7c9f14f51411df3429cfa377476726e406d
- 佐证源码 sha256：
  - HotpicApp.vue：ac70a1943cb7ddcd177775f2f73d9405e0a3f4a0d9615fb1abd522693dab9e65
  - hotpic_core_entity/src/lib.rs：bef384ddde1b63f07acf8d2f68eac15e9a2bd467460ebd27fa39a45eaa964249
- 环境连接串一律占位：postgres://user:pass@localhost:PORT/SCRATCH_DB，口令与端口为占位符（0 真值）。

## 十、修复方向（不在本次实施）

- 缺陷1：方案 A 后端 list 增加可选标题模糊查询参数并由前端 doSearch 传入 keyword；方案 B 前端在 items 上做本地 toLowerCase filter。参照 BBSForum/ConfigDesigner/Meeting 三范本，择一即可。
- 缺陷2：后端 list 映射补 isHot / isCream 权威来源（需先在数据模型定义其语义），或前端统计卡改用后端已产出的字段重新定义统计口径。
- 两份修复均应另立 implementation 任务并配 RED→GREEN 契约测试，本次甄别不改任何源码。
