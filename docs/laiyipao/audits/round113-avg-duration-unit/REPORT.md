# R113 场均时长单位跨端口径一致 — 真浏览器 QA 报告

- 轮次：R113（miniapp battles.vue R20 战斗效率卡「场均时长」毫秒→秒）
- 角色：same-route-qa（真 Chromium QA）
- 基线 HEAD：f4aef2dc2c2355bb956b432370bc1927dbcd72cf（全程未变）
- 日期：2026-11-28
- 环境：H5 dev server 5174（本轮自启，job bash-92a147cea16e4a39）；后端 8080 未起，全 init-script 合成数据

## §1 结论

三视口 390×844 / 768×1024 / 1280×800 真 Chromium 坐实：R20 效率卡「场均时长」由改前裸毫秒 61234.5ms 改为与 admin 同口径的 **61.2s**（合成 avg_duration_ms=61234.5，61234.5/1000=61.2345，toFixed(1)=61.2）。其余三数值字段精度、G132 本地整数命中率卡、AI 诊断文案、令牌三锚点、零横溢等不变量未回退；门禁 G1–G6 全 RC0。**PASS**。

## §2 A 单位修复（逐视口实测）

| 视口 | durationText（DOM 探针） | AX StaticText | msHit | secHit | cw/sw | hOverflow | isLogin |
|---|---|---|---|---|---|---|---|
| 390×844 | 场均时长 61.2s | 场均时长 61.2s | false | true | 390/390 | false | false |
| 768×1024 | 场均时长 61.2s | 场均时长 61.2s | false | true | 768/768 | false | false |
| 1280×800 | 场均时长 61.2s | 场均时长 61.2s | false | true | 1280/1280 | false | false |

- 探针取 .r20-efficiency-row 内 uni-text 逐字文本，三视口 rowTexts 均为：命中率 65.0% / 平均峰值热量 42.3 / 场均漏怪 1.5 / 场均时长 61.2s 四项。
- body.innerText 全页无 61234.5ms（msHit=false）、含 61.2s（secHit=true）。改前 recon 三视口逐字 durationText=场均时长 61234.5ms，缺口已修复。
- 改点源码只读核实：battles.vue:133 模板「场均时长 {{ r20Duration }}s」；:986 r20Duration = computed(() => r20Num(r20Efficiency.value!.avg_duration_ms / 1000).toFixed(1))（除号在参数内，加 ! 非空断言解决 TS18048，模板 v-if=r20Efficiency 守卫运行时安全）。

## §3 B 跨端口径（源码决定性）

admin laiyipao/admin/src/views/DashboardView.vue:508：「场均时长 {{ effNum(efficiency.avg_duration_ms / 1000) }}s」，同字段同除 1000 加 s 口径 → 61.2s。miniapp 本轮与之逐字一致。miniapp 内部其余 6 处时长也均转秒（me.vue:336/464、reactions.vue:222、bag.vue:192、skills.vue:213、verify.vue:447-449），R20 卡为唯一历史裸毫秒点，现已对齐。

诚实边界：admin dev server 未起，未在真浏览器渲染 admin 页，口径来自源码决定性读取。

## §4 C 不变量

| 项 | 三视口实测 | 结论 |
|---|---|---|
| 命中率 | 命中率 65.0%（accuracy_pct=65，toFixed(1)） | 未回退 |
| 平均峰值热量 | 42.3（42.25 → toFixed(1)） | 未回退 |
| 场均漏怪 | 1.5（toFixed(1)） | 未回退 |
| 其余三 computed | r20Accuracy/r20Heat/r20Leak 均 r20Num(...).toFixed(1) 无除1000 | 契约 I1 守 |
| AI 诊断 | 近 30 天命中率 65.0%，场均漏怪 1.5，平均峰值热量 42.3；命中率呈上升趋势，建议优先提升命中与清漏效率。 | 逐字保留 |
| 依据行 | 辅助诊断非权威结算依据，权威请看 replay_hash | 保留 |
| G132 本地卡 | 源码 G132 命中率效率卡 + Math.round(hits / shots * 100) 整数逻辑 | 契约 I2 守 |
| 令牌三锚点 | tokens.css:14 lyp-tokens-v1 / :15 lyp-tokens-v3-r3 / :16 lyp-tokens-r6 | 在 |
| 业务零 --r113- | battles.vue grep 零命中（唯一 3 处在契约自身断言） | 通过 |

## §5 D 门禁（独立复跑，全 RC0）

| 组 | 命令 | 实测 | RC |
|---|---|---|---|
| G1 | r113AvgDurationUnit.contract.test.ts | 9 passed (9) | 0 |
| G2 | battles_r20_efficiency.test.ts（行为测试，文件实际 4 个 it） | 4 passed (4) | 0 |
| G3 | 全量 vitest | 244 passed / 1 skipped (245) files / 2272 passed / 2 skipped (2274) tests | 0 |
| G4 | vue-tsc --noEmit | DONE | 0 |
| G5 | uni build（build:h5） | DONE Build complete | 0 |
| G6 | git diff --check | warning LF→CRLF（非错） | 0 |

gates-out.txt 尾部 GATES_DONE；G1–G6 六条 RC=0 经 ops_bash grep 完整核实（多 job 并发写同文件曾致片段残缺，以最终 RC 行为准）。G3 中 [来一炮] build.attacker 缺失等 stdout 为测试既有告警，非本轮引入。

## §6 截图 sha256sum 实测与亲读

落盘实物逐张 sha256sum 实测（ops_bash），6 张 UNIQUE 6/6：

| 文件 | sha256 |
|---|---|
| r113-battles-390.png | dc4639411e0c52118b15cc388cc309a81694bf8260334ed9ad1d722bf7c91f05 |
| r113-battles-768.png | 6f01dc824bb39f2f161f27cd71db6321974bd4d544e7dafd3840fdd1858e72fb |
| r113-battles-1280.png | eafe8868d56efbfd928cb7354935425d87b8e160483bd7aa9d91e6d93444e718 |
| r113-r20-390.png | 107ba719a09f11714d2b9430fd1fe6b1ad0eff73f27dc40d1a35a3f547af5eb2 |
| r113-r20-768.png | efe728c3665cba4e837a2b8b8467e8ce4df042b8cb484a5488d2957fb210a3a1 |
| r113-r20-1280.png | ab5cce9867ebe65835a9092d6c454cc7743fe043459cd9ec2602124e9662242f |

改前基线（recon round113-b-play/screenshots/，供对照）：battles-390=20a64f747c01652d670d136876b4e4a52694e6b6cf574f9749bf1a5c19d0e341、battles-768=fe07d7397369489c6b217c9bff3b22fc571eddbb362af4a1d3a074dd314d39a4、battles-1280=f2f5ae5e136f3057ade7bed36ec746f8d7dce52422ccf953b79236c3e6b153ea、battles-r20-1280=f076910bd20ddaa7cd793963070a148f30b0543632b751310701dddff5f0cd52。

亲读 2 张非登录页：

- r113-r20-768.png（768×1024，非登录页）：战斗效率趋势·全量战报卡清晰可见「命中率 65.0% 平均峰值热量 42.3 / 场均漏怪 1.5 场均时长 61.2s」，下方两条趋势桶 50.0%/75.0%、AI 诊断块与「去战斗→」CTA，视觉与探针一致。
- r113-r20-1280.png（1280×800，非登录页）：同卡在窄栏居中布局下仍逐字可见「场均时长 61.2s」，上方关卡胜率/星级分布/交战热度卡与下方战报条目完整，无溢出。

## §7 诚实边界

1. 后端 8080 未起，战报/效率数据全经 init-script 合成（avg_duration_ms=61234.5 取自 R20 SPEC 与行为测试真实形状），非真实后端返回；占位令牌 r113-qa-placeholder-token 仅 localStorage 内存注入，零真值。
2. 改前 61234.5ms 引用 t113-B recon 基线，本轮未重做改前/改后 A/B 注入对照（同组件同数据，DOM 探针逐字对比已足证）。
3. admin 61.2s 来自源码 DashboardView.vue:508 决定性读取，admin dev server 未起，未在真浏览器渲染核对。
4. 滚动脚本 scrollIntoView 在 webview 内 window.scrollY 仍为 0（页面滚动容器非 window），但三视口 R20 截图实际均可见效率卡与 61.2s 文本（亲读坐实），不影响判据。
5. 探针 accuracyText/heatText/leakText 正则因跨 uni-text 边界会多吞下一字段尾串，权威字段取 rowTexts 数组逐项，已逐字核对。
6. 行为测试文件实际 4 个 it（任务泛称 13/13），以实测 4 passed 为准。

## §8 hygiene

- HEAD=f4aef2dc2c2355bb956b432370bc1927dbcd72cf（全程未变）。
- git status 非 ?? 项仅 M .gitignore + M laiyipao/miniapp/src/pages/battles/battles.vue + M .../battles_r20_efficiency.test.ts（全为预期上游实施，本 QA 未改业务文件）。
- 审计产出 docs/laiyipao/audits/round113-avg-duration-unit/ 全部 UNTRACKED（data/ 由 .gitignore:699-702 拦，screenshots/ UNTRACKED）。
- auth 五路径全 ABSENT（.env / laiyipao/admin/.env.local / deploy/.local.keys / server/.local.keys / miniapp/.env.local）。
- 零真值：仅回环地址 + 占位令牌；无真实密钥/域名/IP/个人路径。
- 自启 H5 job bash-92a147cea16e4a39 于报告落盘后回收，复验 P5174=000 / P8080=000。QA 库本轮未连。
