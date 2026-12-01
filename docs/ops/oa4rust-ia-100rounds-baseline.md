# oa4rust IA 100 轮重构 — 开工基线台账

> 本团队（oa4rust-ia-100rounds）专用基线记录。每轮收官后由发布负责人（release-ops）追加，作为 100 轮持续迭代的权威续接锚点。
> 与旧 opt1000 系列（权威台账 docs/ops/current-state.md，已至 R658）是不同迭代序列，勿混写。

## 开工门禁（2026-12-02，Asia/Shanghai）

- 状态：PASS
- 基线 HEAD：2555327e09c492abc36d03ed0ad900d0d094be44
- 基线提交摘要：feat(oa4rust): 双前端彻底重构美化 - 统一设计令牌与电靛主色 - PC/移动 bento 与分层 IA - 登录页品牌化 + 视觉契约
- 基线提交时间：2026-12-02 00:13:39 +0800
- 专用分支：ia-business-rebuild-100r（开工时与 main 同 HEAD，无 upstream 跟踪）
- 工作树：git status --porcelain 为空（干净），无未提交改动阻塞门禁
- 远端：origin（公开 GitHub 仓库；真值地址不入库，部署凭据走仓库 Secrets / 本地 .local.keys）
- 排除项：.agent-teams/ 为团队状态区，read-only；本台账不记录任何密钥、口令、真实域名/IP/SSH 端口

## 团队目标（不可缩水）

- oa4rust 前后端业务逻辑与信息架构重构：至少 100 轮持续迭代。
- 每轮 = 实质增量改进 → test-first RED → GREEN → 真浏览器走查 → 独立评审 verdict + findings → 提交推送 → 部署测试服冒烟。
- 第 100 轮且连续轮次零 finding 前不得宣称完成。

## 发布纪律（写入后续所有任务）

1. 唯一提交者：release-ops；其他成员不执行提交/部署，代码写域按各自任务划分。
2. 精确 git add 显式路径，严禁 git add -A / git add .；提交前 git status --porcelain + git diff --cached 自检。
3. 每轮结束即提交推送；推送遇 schannel 握手失败改 http.version=HTTP/1.1 重试。
4. 部署按既有口径：构建 → 提交 → 时间戳备份 → 覆盖 → 重启 → 冒烟。
5. 真实凭据只从 .local.keys / 环境变量读取，严禁入库或回显；提交信息/日志/台账均不写真值。
6. 文档 0 真值；Fail Loud，不静默跳过任何门禁。
7. 台账 CAS 用 stat 真实 rev apply，非 dryRun 预览 rev。

## 轮次记录

| 轮次 | 基线 HEAD | 收官 HEAD | 提交/部署 | 评审 verdict/findings | 备注 |
| --- | --- | --- | --- | --- | --- |
| R0（开工） | 2555327e09 | 待定 | 台账固化 | — | 门禁 PASS，专用分支就绪 |
| R1 | 2555327e09 | 30673cf92c | commit+push PASS（16 files / +1510/-89，无 schannel 重试）；部署冒烟 BLOCKED（测试服凭据/部署脚本/dist 产物均缺，Fail Loud） | needs_revision 60/100；F1【高/blocker】PC 侧栏五领域未落地（t15 已修复，全量 358 files/3351 tests 绿）；F2【中】29 条新路由 redirect 空壳无门面绑定（纳入 R2）；F3【低】新旧 IA 双轨并存（t15 已标废弃） | 精确 git add 16 显式路径；真值扫描 0 命中；QA 真浏览器 E2E 因 BASE_URL/E2E_USERNAME/E2E_PASSWORD UNSET + 端口不可达阻塞，未伪造通过；T2-T5 契约文档与 PC/移动端 IA 重构均已提交 |
| R2 | f813c71cbe | 7a707884e5 | commit+push PASS（8 files / +170/-13，无 schannel 重试）；部署冒烟 PASS（PC/H5 dist 重建、SSH 传输+时间戳备份+原子切换、WEB/H5 hash 全等、跟随 http→https 301 后 PC/H5 HTTP 200 且首页 hash 一致） | pass 90/100；无阻塞 finding；R2-F1【中/治理】契约测试文件置于生产 packages/apis 内，转 R3 治理 | 精确 git add 8 显式路径；真值扫描 0 命中；部署脚本与产物 gitignored 不入库；凭据仅从 .local.keys 读不回显；台账 R1 提交 77fe79822 已在基线 f813c71cbe 中 |
| R3 | 50b5a51d1 | 39a3aff02 | commit+push PASS（4 files / +15/-24，schannel 首次握手失败后重试成功，AB=0/0）；部署冒烟 PASS（PC/H5 dist 重建、SSH 传输+时间戳备份+原子切换、WEB/H5 hash 全等、跟随 http→https 301 后 PC/H5 HTTP 200 且首页 hash 一致） | pass 93/100；零 finding | 精确 git add 5 显式路径（domainFacades.contract.test.ts 无改动，不制造凑数改动）；真值扫描 0 命中；部署脚本与产物 gitignored 不入库。【R2-F1 口径更正，依 t12 评审员 2026-12-02 确认】R2 行把 R2-F1 误记为「契约测试文件置于生产 packages/apis 内」——该目录布局是仓内既有约定（R313/R315 同目录契约 + vitest include **/*.test.ts），非 finding。真实 R2-F1【中/治理】= route-methods.test.ts:145：跨桶平移 2 端点（GET /api/message/unread/count/im、GET .../instant/list/currentperson/count/20/desc）后端无字面注册、仅参数化同族注册，RELOCATED_TO_FACADE 属过渡机制；requiredFix 改到已注册参数化路径（/api/message/unread/count/{}、.../instant/list/currentperson/count/{}/desc）或 BFF 归一后移除集合，不上调基线 187/860。R3 已将 2 端点改到参数化路径并移除 RELOCATED 集合，闭环该项。 |
| R4 | d1773b0171 | 5ce15b19d6 | commit+push PASS（4 files / +358/-2，schannel 首次握手失败后重试成功，AB=0/0）；部署冒烟 PASS（PC/H5 dist 重建、SSH 传输+时间戳备份+原子切换、WEB/H5 hash 全等、PC/H5 HTTP 200 且首页 hash 一致；本地 PC hash=a632cf839a3a8c18f563c5db7b58a858d4baef125788166e5bbbdcee2ba1cdac、H5=c6cdac66bbf696eb033aabbe324e0b521a24c8aac0f6a583ff9f68058a9451d8） | pass 93/100；零阻断 finding；R4-F1【low/范围外】=/app/approval/detail/:id 仍 redirect→旧 process 巨页，待审批列表点「办理」落到旧混杂巨页，与五领域体验不连续，属 t19 范围外、非本轮引入退化，转后续 P2-02 | 精确 git add 4 显式路径（main.ts、WorkbenchToday.vue、ApprovalTodo.vue、R4.iaPageContent.contract.test.ts；契约测试文件不在 t19 原 inScope，工程师 fail-loud 披露、captain 裁决纳入 R4 发布作为回归守卫+变异载体，评审员独立判断裁决成立）；真值扫描 0 命中；部署脚本与产物 gitignored 不入库；凭据仅从 .local.keys 读不回显 |
| R5 | 1318092d0 | 03e2a6cdd | commit+push PASS（4 files / +272/-1，schannel 首次握手失败后第 2 次重试成功，AB=0/0）；部署冒烟 PASS（PC/H5 dist 重建、SSH 传输+时间戳备份+原子切换、WEB/H5 hash 全等、PC/H5 HTTP 200 且首页 hash 一致；本地 PC hash=a9a9c84d8e082a42068bcd239156db6dc0a6e40ab770193d15a6ba8fdc012529、H5=c6cdac66bbf696eb033aabbe324e0b521a24c8aac0f6a583ff9f68058a9451d8） | pass 94/100；零 finding；R4-F1 已根因消除（/app/approval/detail/:id 由 redirect 改 component→ApprovalTaskDetail.vue 四区块领域详情视图，六门面包裹后端已注册路由，点「办理」不再落旧 process 巨页） | 精确 git add 4 显式路径（ApprovalTaskDetail.vue、main.ts、domainFacades.ts、R5.approvalDetail.contract.test.ts；六方法扩展与契约属必须连带，经 captain 裁决补入 R5 发布范围）；真值扫描 0 命中；ProcessWork.vue 未改；基线 187/860/4170 未动；部署脚本与产物 gitignored 不入库；凭据仅从 .local.keys 读不回显 |
| R6 | b821ac7c3 | ad6b3832e | commit+push PASS（4 files / +289/-2，三参数组合 GIT_SSL_BACKEND=openssl + -c http.version=HTTP/1.1 -c http.sslBackend=openssl 一次成功，AB=0/0）；部署冒烟 PASS（PC/H5 dist 重建、SSH 传输+时间戳备份+原子切换、WEB/H5 hash 全等、PC/H5 HTTP 200 且首页 hash 一致；本地 PC hash=cb5a4f69103afdbc55f7e123fe26ac714e83f3bc3f1fb2fd1d1e97989eddd775、H5=c6cdac66bbf696eb033aabbe324e0b521a24c8aac0f6a583ff9f68058a9451d8） | 首评 needs_revision 85/100（R6-F1【高】审批三态切换后按钮无响应死按钮；R6-F2【中】字符串断言脆弱）→ t27 修复 → R6b 复评 pass 95/100 零 finding；R6-F1/F2 已闭环 | 精确 git add 4 显式路径（OrgDirectoryView.vue、domainFacades.ts、main.ts、R6.orgDirectory.contract.test.ts；契约测试不在 t25 原 inScope，工程师 fail-loud 披露、captain+评审员裁决纳入作为回归守卫+变异载体）；真值扫描 0 命中；OrgDirectoryApp.vue 未改；基线 187/860/4170 未动；部署脚本与产物 gitignored 不入库；凭据仅从 .local.keys 读不回显 |
| R7 | 70b2c72d9 | 0e5aed303 | commit+push PASS（4 files / +278/-1，三参数组合 GIT_SSL_BACKEND=openssl + -c http.version=HTTP/1.1 -c http.sslBackend=openssl 一次成功，AB=0/0）；部署冒烟 PASS（PC/H5 dist 重建、SSH 传输+时间戳备份+原子切换、WEB/H5 hash 全等、PC/H5 HTTP 200 且首页 hash 一致；本地 PC hash=c59b21315cc6f935181327e3508a0f4b27be84dc3980a3f4444ba653bb83d468、H5=c6cdac66bbf696eb033aabbe324e0b521a24c8aac0f6a583ff9f68058a9451d8） | pass 94/100 零 finding；/app/content/documents 由 redirect→/app/file 改 component→ContentDocumentsView.vue；检索四件套（搜索/栏目/收藏/点开）真消费；/app/file redirect 5→4 语义更新经评审确认合法（toBe(4) 为活断言） | 精确 git add 4 显式路径（ContentDocumentsView.vue、domainFacades.ts、main.ts、R7.contentDocuments.contract.test.ts；契约测试不在 t30 原 inScope，工程师 fail-loud 披露、captain+评审独立裁决纳入作为行为守卫+变异载体）；真值扫描 0 命中；DocumentApp.vue 未改；基线 187/860/4170 未动；部署脚本与产物 gitignored 不入库；凭据仅从 .local.keys 读不回显 |
| R8 | 0e5aed303 | 9698ec8bd | commit+push PASS（5 files / +273/-3，三参数组合 GIT_SSL_BACKEND=openssl + -c http.version=HTTP/1.1 -c http.sslBackend=openssl 一次成功，AB=0/0）；部署冒烟 PASS（PC/H5 dist 重建、SSH 传输+时间戳备份+原子切换、WEB/H5 hash 全等、PC/H5 HTTP 200 且首页 hash 一致；本地 PC hash=01c4013d218705d08a42f9ab566b76c6e677a2d4ea30248169f138d4e78cdfeb、H5=c6cdac66bbf696eb033aabbe324e0b521a24c8aac0f6a583ff9f68058a9451d8） | pass 94/100 零 finding；/app/content/files 由 redirect 空壳改 component→ContentFilesView.vue（目录树+文件列表+上传入口同页）；三交互真消费（selectedFolderId 进 queryKey、keyword→appliedKeyword→matchKw、onUpload 调门面+uploadStatus）；/app/file redirect 4→3 经 M1 变异确认活断言（回退时 R7 toBe(3) 同步转红），process redirect 仍 toBe(5) | 精确 git add 5 显式路径（ContentFilesView.vue、main.ts、domainFacades.ts、R8.contentFiles.contract.test.ts、R7.contentDocuments.contract.test.ts；后两契约不在 t33 原 inScope，工程师 fail-loud 披露、captain+评审独立裁决纳入作为行为守卫+变异载体与活语义更新）；真值扫描 0 命中；FileManager.vue 未改；基线 187/860/4170 未动；部署脚本与产物 gitignored 不入库；凭据仅从 .local.keys 读不回显 |
| R9 | 8751a7a11c | 698687ee4a | commit+push PASS（8 files / +246/-5，三参数组合 GIT_SSL_BACKEND=openssl + -c http.version=HTTP/1.1 -c http.sslBackend=openssl 一次成功，AB=0/0）；部署冒烟 PASS（PC/H5 dist 重建、SSH 传输+时间戳备份+原子切换、WEB/H5 hash 全等、PC/H5 HTTP 200 且首页 hash 一致；本地 PC hash=8f3f536b44c34669f727837a7140b88938edeebb60eff79fefda0a8cc25618c1、H5=c6cdac66bbf696eb033aabbe324e0b521a24c8aac0f6a583ff9f68058a9451d8） | pass 94/100 零 finding；/app/approval/started 由 redirect 空壳改 component→StartedWorkView.vue（我发起的审批列表+当前节点+催办同页）；筛选与催办真消费，urgeTask 命中 fixture L3411；process redirect 基线 6→5→4 经 M1 变异确认活断言（回退时四契约 toBe(4) 同步转红） | 精确 git add 8 显式路径（StartedWorkView.vue、main.ts、domainFacades.ts、R9.startedWork.contract.test.ts、R5/R6/R7/R8 四份契约 process redirect 基线同步；domainFacades 与其它轮共用，精确定位追加 urgeTask，契约与基线同步经 captain 裁决纳入 R9 发布范围）；真值扫描 0 命中；ProcessWork.vue 未改；基线 187/860/4170 未动；部署脚本与产物 gitignored 不入库；凭据仅从 .local.keys 读不回显 |
| R10 | e8404a3f7c | 718c212fec | commit+push PASS（2 files / +169/-4，三参数组合 GIT_SSL_BACKEND=openssl + -c http.version=HTTP/1.1 -c http.sslBackend=openssl 一次成功，AB=0/0）；部署冒烟 PASS（PC/H5 dist 重建、SSH 传输+时间戳备份+原子切换、WEB/H5 hash 全等、PC/H5 HTTP 200 且首页 hash 一致；本地 PC hash=8f3f536b44c34669f727837a7140b88938edeebb60eff79fefda0a8cc25618c1、H5=61eac29e018d8797a014a5cc26ab7adf54d71bf7db7228559da38ca2ee22c591） | pass 95/100 零 finding；双端重构移动端首轮；index.vue 增量重组为「今日焦点」叙事区（真消费 pendingBadgeText/todayRecords/notices/noticesError 四项）+公告摘要前 3 条点击走 viewNotice 全文弹窗、空态 role=alert 不造假；守卫零破坏（R540.h5PressableKeyboard/R1.mobileIA/pages.json/services/design-system/design-tokens git diff 全空、guardDiffBytes=0）、基线 187/860/4170 未动 | 精确 git add 2 显式路径（index.vue、todayFocus.contract.test.ts；契约不在 t39 原 inScope，工程师 fail-loud 披露、captain+评审独立裁决纳入作为行为守卫+变异载体）；真值扫描 0 命中；test:mobile 94f/658t、pnpm test 365f/3395t、H5/MP build exit0；部署脚本与产物 gitignored 不入库；凭据仅从 .local.keys 读不回显 |
