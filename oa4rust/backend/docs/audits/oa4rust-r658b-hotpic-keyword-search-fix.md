# OA4Rust R658b HotpicApp keyword 死绑定搜索 P2 真修复审计

- 任务: t397 R658b implementation(真修复)
- 关联甄别: R655c 缺陷1 keyword 死绑定(P2),见 oa4rust-r655c-hotpicapp-two-defects.md
- 基线 HEAD: 4f646952676147fc3068844eb7c416eaa1fd65f4
- 判级: P2(沿用 R655c,非新判级,本次不出新 finding)
- docSha: 73f79797c394556a4cf9189b68d763d793a43f668857314a237a8fcc322b4dc9

## 一、缺陷与修复结论
HotpicApp 搜索框经 v-model 绑定 keyword,但 doSearch() 原先只请求全量列表 /api/hotpic/core/entity/list 并直接 items.value=list,既不向后端传关键词也不做本地过滤,关键词完全无效,搜索等价于刷新。本次在 doSearch 解包出 list 后增加一步本地大小写不敏感 title 过滤:keyword 为空时保持全量,非空时仅保留 title 命中项。后端该 list 端点无参(SQL 无 WHERE title LIKE),故采用本地过滤与兄弟页 ConfigDesignerApp.vue 的既有做法一致,不改后端、不改端点契约。

## 二、源码锚点(逐行零改核实)
oa4rust/frontend/apps/desktop/src/views/HotpicApp.vue:
  :14 AdminToolbar v-model=keyword search-placeholder=搜索热帖 @search=doSearch @refresh=doSearch
  :16 input v-model=keyword @keyup.enter=doSearch
  :17 button @click=doSearch
  :98 const keyword=ref("")
  :248-263 doSearch() 请求全量并解包 items.value=list
  :256 新增 const q=keyword.value.trim().toLowerCase()
  :257 新增 items.value=q?list.filter(按 title 小写 includes q):list
范本 ConfigDesignerApp.vue:256-264 filteredItems 内按 searchKey 做 toLowerCase 本地过滤。
后端 oa4rust/backend/crates/hotpic_core_entity/src/lib.rs:72-130 list() 无参 GET,SQL SELECT id,application,info_id,title,base64 WHERE deleted_at IS NULL 及可见范围门 ORDER BY create_time DESC LIMIT 20,无标题模糊谓词。

## 三、判级依据(沿用 R655c P2,非新判级)
非 P1:无越权、无数据破坏、无落库损坏,纯前端交互缺陷。
非 P3:用户主动发起的核心搜索交互完全失效,输入关键词后无法定位目标热帖,属功能不可用而非纯展示失真。
定为 P2:核心列表页搜索不可用但列表 LIMIT 20 影响面有限,且刷新/其他入口仍可取数据。
缺陷2(统计卡 isHot/isCream 字段错配,R655c 判 P3)不在本轮修复范围:后端五键无数据源,本次不改后端,据实披露。

## 四、修复方案(最小改动,仅 2 行新增)
仅改 HotpicApp.vue doSearch 解包之后两行:计算归一化关键词 q,再按 q 决定是否本地过滤。未改 :252 端点、:253-255 解包、:258-263 错误处理与 finally,未改 stats 统计卡,未改后端,未重构。

## 五、真测试方法(可执行,非静态文本断言)
契约 oa4rust/frontend/apps/desktop/src/views/HotpicApp.search.contract.test.ts(tracked):
node:fs readFileSync 读 HotpicApp.vue 与后端 lib.rs 源码,ts.transpileModule 转 JS,new Function 从源码提取 doSearch 真实执行。
注入 api/keyword/items/loading/loadError/describeListError 桩;backendRows 三行(title 分别为 Alpha Post、beta news、ALPHA again,仅含 id/application/infoId/title/base64 五键)。
7 用例:T1 源码锚点含端点且可提取执行;T2 keyword 空返回全量 3 行;T3 命中 alpha 剩 2 行;T4 大小写不敏感 ALPHA 与 alpha 结果一致(T3 与 T4 同为 id 1 与 3);T5 不匹配关键词返回空数组;T6 源码守卫含 keyword.value 与 toLowerCase 与 title;T7 据实披露后端 lib.rs 含 infoId 且不含 isHot/isCream/is_hot/is_cream。
对照组(T4/T7)证明修复后的正确性来源,非仅断言文本存在。

## 六、决定性实测(RED→GREEN)
RED(真父旧 doSearch 无过滤):4 failed|3 passed EXIT=1,T2-T6 中依赖过滤的臂失败,T6 断言 keyword.value 失败,为正确 RED 形态。日志 oa4rust/test-results/r658b-contract-red.log sha256=721abf32361b2099f8aa68ed33f1ae6869175fdb027a337a9e19cac20979aa54。
GREEN(修复后):7/7 passed EXIT=0。日志 oa4rust/test-results/r658b-contract-green.log sha256=1afd4ece4555aecc5837f702b09952120da4dd5c90ede7cf4e77f6d341129f69。

## 七、三 verify 结果
V1 定点契约 vitest:7/7 passed EXIT=0。
V2 desktop tsc --noEmit(-p frontend/apps/desktop/tsconfig.json):EXIT=0(.vue 为 tsc 盲区,据实披露:tsc 不校验 .vue 内部脚本)。
V3A 测试文件 biome:首跑 EXIT=1(format 2 errors,new Function 参数需逐行),biome check --write 后 EXIT=0(剩 2 infos)。
V3B HotpicApp.vue biome:EXIT=1 Found 1 error(:269 hotpicWriteSucceeded 调用格式),为基线既有——用 git show HEAD 还原到临时文件跑 biome 同样 Found 1 error(:198/:227/:269 三处 Formatter),证实非本次引入;本次改动 :256/:257 在 diff 中为未改动上下文行,零新增错误。据实 Fail Loud,不宣称 Vue 文件 biome 全绿。

## 八、Fail Loud 据实披露
未运行 GUI 浏览器端到端,以 ts.transpileModule+new Function 真实执行源码表达式替代,据实说明。
本环境 vitest 失败退出码为 1(RED),非某些任务模板所述 101,以实测 EXIT 为准。
后端 lib.rs SHA 首取因 workdir 与路径前缀不匹配命令链中断,已用正确路径重取成功。
基线临时对照文件 rm658b_base_tmp.vue 已通过 ops_stat 取 revision 后 ops_remove 删除,零残留。

## 九、SHA 分列(据 meta,口径不同不可互算)
- docSha: 73f79797c394556a4cf9189b68d763d793a43f668857314a237a8fcc322b4dc9
- runnerSha(契约测试 source 全文 sha256): 39dbcd5ff3d71455485ca221c5312c98d72e79e2417dd7af44c2858d44f491b6
- sourceSha(修复后 HotpicApp.vue 全文 sha256): dd30a1cf03cfe65fe1ff150a956710d12d3ef9a36cf1e4c01a4b33abea1562e0
- 佐证 lib.rs sha256: bef384ddde1b63f07acf8d2f68eac15e9a2bd467460ebd27fa39a45eaa964249
- 范本 ConfigDesignerApp.vue sha256: bb5814c462a527c12376550da0992f0b7a203d18eb8b554b5a2c4a3e51e554b5
- docSha 口径:除 docSha 行外正文按 LF 连接去尾部换行后 sha256,可复算自验;runnerSha/sourceSha 为文件全文 sha256,与 docSha 口径不同,不可互算。

## 十、写域与交付
写域精确 3 文件:M HotpicApp.vue + A HotpicApp.search.contract.test.ts + A 本文档。
精确 git add 仅上述 3 文件,不用 -A;提交前核对 STATUS 零外溢,其他未跟踪目录属他人不碰。
推后 fetch 核实 LOCAL=UP=REMOTE 一致。临时探针与日志位于 gitignored 的 test-results/ 目录,不入库。
