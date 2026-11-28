# R113 场均时长单位跨端口径一致 部署后真浏览器复查报告

## 1 范围与方法

在发布产物上复查 R20 战斗效率卡「场均时长」由裸毫秒 61234.5ms 改为与 admin 同口径的 61.2s，对齐 QA 报告与终审 verdict=pass。H5 bundle index-4AeixQLg.js，sha256 77cfc07e9d37957f3bb6501f0c332521f8e5100fc9e2022ce05caa58c530c3cd，产物路径 laiyipao/miniapp/dist/build/h5，后端未改动。具体提交见 git log。python -m http.server 5201 静态服务 HTTP200，agent-browser 0.41.1 单 driver 独占。QA 的 r113-init.js 经 XHR.open/send 双 patch + fetch patch + localStorage 合成 config（含 efficiency.avg_duration_ms=61234.5）/wallet/me/battles，使 R20 效率卡在生产构建自然渲染（不依赖 Vue setupState，无需 dev server，同 R106/R107/R109/R110/R112）。占位令牌 r113-qa-placeholder-token exp2099 仅内存注入零真值。三视口 414x896 / 820x1180 / 1440x900。每视口：close-open-viewport-wait4-PROBE_TOP probe-AX snapshot-SHOT_PAGE-scroll-r20-PROBE_R20 probe-SHOT_R20。首轮 driver 用 while read here-string 把三视口当一行致 set viewport 被管道误解析（cw=1258），已改 for spec + set -- 重写并重跑，本轮数据取自重跑结果。

## 2 三视口逐视口证据

三视口全绿（data/pd-summary.json，ALL_OK=True，COUNT=3）。每视口判据：durationText 逐字 = 场均时长 61.2s；msHit=false（全页无 61234.5ms）、secHit=true（含 61.2s）；rowTexts 四项逐字 = 命中率 65.0% / 平均峰值热量 42.3 / 场均漏怪 1.5 / 场均时长 61.2s；cw=sw=W，hOverflow=false，isLogin=false；AX snapshot 含 StaticText 场均时长 61.2s；PROBE_TOP 与 PROBE_R20 一致；每视口 2 张截图。

| 视口 | durationText | msHit | secHit | rowTexts | cw=sw | AX | 截图 |
|---|---|---|---|---|---|---|---|
| 414x896 | 场均时长 61.2s | false | true | 四项逐字一致 | 414=414 | 命中 | 2 |
| 820x1180 | 场均时长 61.2s | false | true | 四项逐字一致 | 820=820 | 命中 | 2 |
| 1440x900 | 场均时长 61.2s | false | true | 四项逐字一致 | 1440=1440 | 命中 | 2 |

## 3 跨端口径与不变量

admin 61.2s 来自源码 laiyipao/admin/src/views/DashboardView.vue:508「场均时长 {{ effNum(efficiency.avg_duration_ms / 1000) }}s」，同字段同除 1000 加 s 口径。miniapp battles.vue:133 模板加 s、:986 r20Duration = r20Num(r20Efficiency.value!.avg_duration_ms / 1000).toFixed(1) 与 admin 逐字对齐（除号在参数内，非空断言解 TS18048，模板 v-if 守卫运行时安全）。不变量保持：其余三数值字段精度（命中率 65.0% / 峰值热量 42.3 / 漏怪 1.5）、G132 本地整数卡、AI 诊断逐字文案、令牌三锚点（tokens.css:14/15/16）、零横溢，均未回退（QA 第4节、契约 I1-I6 静态守）。

## 4 门禁与 Go

QA data/gates.sh G1-G6 全 RC0：G1 契约 9/9、G2 行为 4/4、G3 全量 244 passed|1 skipped (245) files / 2272 passed|2 skipped (2274) tests、G4 vue-tsc --noEmit、G5 build:h5、G6 git diff --check（仅 LF 转 CRLF 提示非错）。Go：TestNoInfraIdentifiersInRepo PASS 8.22s cached；TestNoRealSecretsInRepo SKIP 非 PASS（secrets_leak_test.go:182 读不到 .local.keys，真值扫描守卫未执行，不冒充 PASS）。

## 5 截图 sha256

6 张 UNIQUE 6/6，与 QA6 图交集 0：

| 文件 | sha256 |
|---|---|
| pd113-battles-414.png | b19892828170c49363dd315a37c942ae975a5b5a26fddbf35114ff134eac2dc7 |
| pd113-r20-414.png | 901ad2765e9e5ae9811a67c5ca46fd62f665062c6866dbbe70486c3a02e48aa0 |
| pd113-battles-820.png | 9416a12803798b56acf7c84e5ab56f01fbe5b57188c763cf88141d4c2208f6b4 |
| pd113-r20-820.png | 753555a68f6e85bf36c270a9deb8e84d0d5ceecbb97aa13d906c5560d2b59d18 |
| pd113-battles-1440.png | 7330233d73194e679c3d08d91287fff691febd840eae49d154c1d823f6abc92a |
| pd113-r20-1440.png | 66985f411c4ce5c5f70e8d8ccc7f422c3a6eab194659602a69c9d95288c97116 |

亲读 2 张非登录页：pd113-r20-820（820x1180 战斗效率趋势·全量战报卡逐字可见命中率 65.0% / 峰值热量 42.3 / 场均漏怪 1.5 / 场均时长 61.2s，下方趋势桶与 AI 诊断块完整）、pd113-battles-1440（1440x900 我的战报页，顶部战绩总账/关卡胜率/星级分布/交战热度完整，非登录页），与探针一致。

## 6 诚实边界

1 后端 8080 未起，战报数据全 init-script 合成，令牌零真值。2 改前 61234.5ms 引用 recon 基线，未重做 A/B 注入对照。3 admin 61.2s 来自源码决定性读取，admin dev server 未起未在真浏览器渲染。4 scrollIntoView 后 window.scrollY 仍为 0，但截图实见效率卡与 61.2s。5 探针 accuracyText/heatText/leakText 正则跨 uni-text 边界会多吞下一字段尾串，权威取 rowTexts 数组。6 行为测试文件实际 4 个 it，以实测为准。7 首轮 driver 视口循环 bug（cw=1258）已重写修复并重跑。8 截图亲读 2/6。9 Go TestNoRealSecretsInRepo SKIP 非 PASS。10 生产构建可直接注入（网络层合成）系本轮特性，R103/R104/R105 的 setupState 闭包化变更仍需 dev server。

## 7 结论与 hygiene

结论：发布产物三视口真浏览器复查，场均时长 61.2s / 裸毫秒消失 / rowTexts 四字段 / AX / 零横溢 / 跨端口径全部通过，与 QA PASS 和终审 verdict=pass 一致，无阻断项。hygiene：发布链 5 提交见 git log；postdeploy data/ 被 .gitignore:702 拦截，git ls-files 计数 0；auth 七路径全 ABSENT；.gitignore 702 行 R113 四规则 699-702；工作树非 ?? 项 clean；git diff --check RC0。