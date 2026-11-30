# R121 结果数实时播报语义 · 生产构建 postdeploy 复查报告

## 1 范围与方法

- 复查对象：R121「七页筛选结果数 `aria-live="polite"` + `role="status"` 实时播报语义」在生产构建（非 dev server）下的真实表现，覆盖公告（announcements）、敌人图鉴（enemies）、装备图鉴（equipment）、宝石图鉴（gems）、反应图鉴（reactions）、技能图鉴（skills）、皮肤图鉴（skins）七页。
- 生产 bundle：`assets/index-DEonzi6x.js`，sha256 `6f56c1fdd83aab0c1c4ad89713cf970668941ec98fa4178846e94386c6762130`（`laiyipao/miniapp/dist/build/h5/index.html` 引用；产物路径 `laiyipao/miniapp/dist/build/h5`）。构建提交见 git log。
- 方法：本地静态服务（127.0.0.1:5201）托管生产 H5 产物，真 Chromium（agent-browser 0.41.1）以 init-script 在**网络层**注入（XHR.open/send 双 patch + fetch patch + localStorage 写配置缓存），使七页 `.result-count` 自然渲染；不依赖 Vue setupState，无需 dev server（同 R106/R118/R120 口径）。注入令牌 `r121-qa-placeholder-token`（exp 2099）仅内存占位，零真值。
- 三视口：414×896、820×1180、1440×900。每组合采集 DOM 探针（`.result-count` 的 role/aria-live/txt/显示/可见性 + cw/sw/横溢/是否登录页）、AX `[role=status]` 探针、截图；截图在探针后拍。

## 2 逐视口逐页证据

| 页面 | 视口 | 结果数 | role=status | aria-live | 结果文本 | 零横溢 | 非登录页 | AX status | 判定 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| announcements | 414×896 | 1 | 1/1 | polite | 共 3 条公告 | cw=sw=414 | true | 1 | PASS |
| announcements | 820×1180 | 1 | 1/1 | polite | 共 3 条公告 | cw=sw=820 | true | 1 | PASS |
| announcements | 1440×900 | 1 | 1/1 | polite | 共 3 条公告 | cw=sw=1440 | true | 1 | PASS |
| enemies | 414×896 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=414 | true | 1 | PASS |
| enemies | 820×1180 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=820 | true | 1 | PASS |
| enemies | 1440×900 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=1440 | true | 1 | PASS |
| equipment | 414×896 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=414 | true | 2 | PASS |
| equipment | 820×1180 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=820 | true | 2 | PASS |
| equipment | 1440×900 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=1440 | true | 2 | PASS |
| gems | 414×896 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=414 | true | 3 | PASS |
| gems | 820×1180 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=820 | true | 3 | PASS |
| gems | 1440×900 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=1440 | true | 3 | PASS |
| reactions | 414×896 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=414 | true | 1 | PASS |
| reactions | 820×1180 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=820 | true | 1 | PASS |
| reactions | 1440×900 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=1440 | true | 1 | PASS |
| skills | 414×896 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=414 | true | 3 | PASS |
| skills | 820×1180 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=820 | true | 3 | PASS |
| skills | 1440×900 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=1440 | true | 3 | PASS |
| skins | 414×896 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=414 | true | 1 | PASS |
| skins | 820×1180 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=820 | true | 1 | PASS |
| skins | 1440×900 | 1 | 1/1 | polite | 显示 2 / 共 2 条 | cw=sw=1440 | true | 1 | PASS |

解析器输出 `ALL_OK=True`，`COUNT=21`，21 组逐项 PASS：`.result-count` 唯一节点（n=1）、role=status、aria-live=polite、零横溢（cw=sw）、非登录页、AX `[role=status]` 至少 1 节点。AX status 数含页面额外的 AI 空态播报节点（equipment/gems/skills 各自带 1-2 个其它 role=status），本表 AX status 列为该页探针计数，均含 `.result-count` 本身。

## 3 动态播报与 AX

- 动态播报（`aria-live=polite` 随筛选变化更新结果文本）在 QA 阶段以 enemies@768 单页坐实：筛选前「显示 2 / 共 2 条」→ 筛选后「显示 0 / 共 2 条」，changed=true。本轮 postdeploy 为静态 DOM/AX 三视口覆盖，未重做动态筛选序列，动态语义沿用 QA 证据。
- AX 侧：21 组均以 `[role=status]` 探针确认至少一个 status 节点携带结果数文本；QA 阶段另以 snapshot 在 announcements-768 / skills-768 两页确认 status 下 StaticText 结果数。

## 4 门禁与 Go

- QA 门禁 G1-G6 全 RC0：契约 12/12 + 四组回归 50/50 + 全量 vitest（248 files | 1 skip / 2337 tests | 2 skip）+ vue-tsc + build:h5 + git diff --check；实施/QA/终审三轮已验证，发布轮 H5 重建 RC0（见 git log）。
- Go（workdir `laiyipao/server`）：`TestNoInfraIdentifiersInRepo` PASS 8.22s（cached）；`TestNoRealSecretsInRepo` SKIP 非 PASS（`secrets_leak_test.go:182` 读不到 `.local.keys`，真值扫描守卫未执行，如实标注，不冒充 PASS）。本轮为纯 miniapp 前端改动，Go 守卫仅作仓库级旁证。

## 5 截图 sha256 表

| 截图 | sha256 |
| --- | --- |
| pd121-announcements-414.png | 1bbd2231d93779242c8e4169aafb318d50f0690896ff941b01d956a0c2d7a878 |
| pd121-announcements-820.png | 379db7a4a806804aaccfb733310f8ede42715a36de82919c5c6476fcea08a997 |
| pd121-announcements-1440.png | 4f406ca7e0bc51380cc24d40c83508947d2b1776c689228842cfe8a879dd9564 |
| pd121-enemies-414.png | 28dd1553f4772999e0fc0be885202bf4d78828a0a80ea3196cb65319dcd7e0cd |
| pd121-enemies-820.png | b03ff67e1a87d54fcba9a8423f57e504b4565d0b3642e035451f6d6d81cf247e |
| pd121-enemies-1440.png | adeeef1d25bf522b2ac9f1823b2a4e911db303989a30e91f51c5d07dd2583fab |
| pd121-equipment-414.png | 1f6b8d5c29bd9a4fc7ec7464557d3826df17c097cc3274cd33c3edd3c1089789 |
| pd121-equipment-820.png | 5a95ff5b1b281b655510b8e8a9ccf65a8729dd68afe927aca66088233e53a0da |
| pd121-equipment-1440.png | fe1cdb4155b8ed0213ed24712d089aa605aa3c7bf64fe07adedfb3c4b707f4f4 |
| pd121-gems-414.png | 195aeb9b0d79c0299fc81f5daaa75f84ec7e6cdad766b6ff2bba8a214ff06da9 |
| pd121-gems-820.png | 9b4bbd8f3dc137ab3f1ac1221e165a7ff42e7c5f69c1ef8f1beac10c7174c581 |
| pd121-gems-1440.png | f8f564abd15b413f07c489bb733957e93a6a0284e6a855e9cc37417cfbc3f95d |
| pd121-reactions-414.png | cdb4543122c049bbe0e34ae2d03eef729b87d5210c758c800821acddc3045f0c |
| pd121-reactions-820.png | 9164274fdea05dce75dfc6d3fdcf63ade05677fcdd8e6e4d1f477d16407e89aa |
| pd121-reactions-1440.png | 6cfb51a2f41e720d0f1e8ec7af08c288ee96e961779a6bcafbc9437ecd87f811 |
| pd121-skills-414.png | 0bc07ebf114d0d02857cdd839b7ed30a31ff70a7ea263e72ddd8084873b336b7 |
| pd121-skills-820.png | cbe9f2131a2901c33cc8776e704db9b06c9cddd2352b2682453c4e4b4e4c30ed |
| pd121-skills-1440.png | 8688877a6df39897768cef0d8e41b80786e06457b2d2013986adac8a15a1aaff |
| pd121-skins-414.png | b199dce18658e848a8c0a8711605b456bf1ead03126e38cbe02ce50d01bc35e8 |
| pd121-skins-820.png | e5933340f567826dee2aeed90b4470b62fe973157a77969394601884ce40be0b |
| pd121-skins-1440.png | 355298d623fc2b505baf56f1824990ec09919d2700541db3882312770f1d2dc0 |

21 图 sha256sum 实测 UNIQUE 21/21，与 QA 21 图交集 0（逐张 sha 比对）。亲读 2 张非登录页：`pd121-enemies-820.png`（敌人图鉴 AI 克制诊断卡 + 类别/元素筛选 chip）、`pd121-skills-1440.png`（技能构筑 + 收集进度 + 结果数「显示 2 / 共 2 条」），均真实渲染非空壳，sha 与工具 attachmentId 一致。

## 6 诚实边界

- 后端 8080 未起：全部数据由 init-script 网络层合成，占位令牌仅内存、零真值；非真实后端联调。
- 动态播报语义沿用 QA enemies-768 单页证据，本轮 postdeploy 未逐页重做动态筛选序列；skills 动态播报输出缺失，未作独立证据。
- AX 侧以 `[role=status]` 属性探针覆盖 21 组；QA 阶段 snapshot 文本覆盖 announcements-768 / skills-768 两页，其余页未逐页 snapshot。
- QA announcements-768 首跑 about:blank 已单独补测坐实；改前基线引用 recon，未重做 A/B；契约两处自身断言缺陷在规范轮已修复。
- 解析脚本首版误用字段名 `aria-live`（探针实际字段 `live`）造成首轮 ALL_OK=False，为解析 bug 非实现缺陷，修正字段名后重跑 ALL_OK=True；如实披露。
- 截图亲读 2/21；Go `TestNoRealSecretsInRepo` 为 SKIP 非 PASS；全量测试含 2 skipped，既有 stderr（build.attacker 缺失 / Failed to resolve directive aria-native）与 LF→CRLF warning 非本轮引入。

## 7 结论与 hygiene

- 结论：R121 七页结果数 `aria-live=polite` + `role="status"` 实时播报语义在生产构建三视口真浏览器复查全绿（21/21），零横溢、非登录页、AX status 完整，PASS。
- hygiene：auth 七路径全 ABSENT；本轮 `data/`（driver 输出与合成脚本，由 `.gitignore` 规则拦）tracked 数 0，仅报告与 screenshots 入库；`.gitignore` 718 行（R121 两 data 规则 717-718）；工作树改动仅限本轮五批，git diff --check RC0。
