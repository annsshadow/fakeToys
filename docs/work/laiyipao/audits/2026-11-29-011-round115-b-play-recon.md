# R115-B 玩法数据维度自由侦察报告

- 轮次：R115-B（玩法内容 / 数据口径 / 数值可读性）
- 侦察人：same-route-reviewer
- 基线 HEAD：33830cbf206fb420d9fb74ca99826f681531e4d7（全程未变，非 ?? 项 NONE）
- 日期：2026-11-29
- 交付物：本报告 + docs/laiyipao/audits/round115-b-play/{data,screenshots}/

## §0 摘要与裁定

**裁定：无推荐候选，不立轮，列观察项。** 本轮按队长全局授权穷尽玩法数据维度诸方向（数值单位口径 amplify_pct / knockback、胜率精度跨端、同页时长精度、推荐收益因果链、图鉴筛选分组、空态 CTA），逐条核对四条件（①真实缺陷可感知 ②权威口径明确 ③修复目标一致唯一 ④可复现坐实）后，全部为「双端口径已一致 / 精度偏好差异 / 反向权威锁定 / 诚实文案完整 / 非缺陷」，无一条满足四条件全中。与 R108-B（marginalGain 量纲，反向权威）、R112-B（lyp-text-1 回退色=主文色无感知差异）、R114-B（胜率精度偏好差异）同构：诚实空态，不制造轮次。

核心决定性证据：服务端 amplify_pct=600（千分比）在 admin 图鉴展示为 +60%、miniapp 展示为增幅 60%，双端口径一致且被源码权威注释钉死；真 Chromium admin 三视口逐字坐实 +60% / +30% / +45%。不存在跨端口径漂移，不构成 R113 式真实缺陷。

## §1 侦察范围与方法

- 静态审计：miniapp 19 页 vue（battles/me/reactions/stage/battle/rank/skills/equipment 等）+ admin 12 视图（DashboardView/BattlesView/WikiView/LevelsView/EconomyView 等）+ 双端契约测试。
- 权威检索：docs/laiyipao/design/2026-11-22-001-ai-visual-system.md 全文检索百分比 / 小数位 / 精度 / 口径 / toFixed，无「百分比统一保留几位小数」正向权威条款；1G.5(:610-614)、1H.5(:644-648)、1I 章均为令牌 + test-first + AI 四判据 + 验收门禁，不锁数值展示精度。
- 真浏览器坐实：agent-browser 真 Chromium 三视口 390x844 / 768x1024 / 1280x800，后端 8080 未起，用 init-script 合成 config / 令牌 / 接口响应（回环 + 占位口令，零真值），截图逐张 sha256sum + 亲读非登录页。
- init 脚本：docs/laiyipao/audits/round115-b-play/data/r115-admin-init.js（合成 cfg + reactions 三条 + reaction_usage，patch XHR/fetch 并补 text() 方法）、r115-mini-init.js。

## §2 四条件裁定表

| 方向 | ①真实缺陷 | ②权威口径 | ③目标唯一 | ④可复现 | 裁定 |
| --- | --- | --- | --- | --- | --- |
| amplify_pct 单位口径（重点） | 否：双端一致 | 是：权威注释钉死千分比 /10 | 是 | 是：admin 三视口坐实 | 不立轮（反向权威 + 无缺陷） |
| knockback 单位口径 | 否：双端一致 /10 与 /1000 | 是：契约钉死 | 是 | 是：源码 + 截图 | 不立轮 |
| 胜率精度跨端 | 否：量级一致各端自洽 | 否：无统一小数位权威 | 否 | 是 | 不立轮，观察项 O1 |
| me 页时长精度 | 否：同为秒仅精度 | 否 | 否 | 是 | 不立轮 |
| 推荐收益因果链 | 否：因果 + 诚实边界完整 | — | — | 是 | 不立轮 |
| 图鉴筛选分组 / 空态 CTA | 否：确定性 + 文案完整 | — | — | 是 | 不立轮 |

## §3 决定性证据：amplify_pct 双端口径一致

- admin 权威注释 laiyipao/admin/src/views/WikiView.vue:676-683 逐字：受击增伤是千分比，服务端 AmplifyPermille（superconduct=600 → +60%），直接拼 % 会把效果夸大 10 倍，与 miniapp 反应图鉴口径也不一致。
- admin 换算函数 amplifyPctText(v) = v / 10（WikiView.vue:679-681），展示 +{{ amplifyPctText(row.amplify_pct) }}%（:944）。
- miniapp 展示 增幅 {{ r.amplify_pct / 10 }}%（laiyipao/miniapp/src/pages/reactions/reactions.vue:227）。
- 真浏览器 admin 图鉴页三视口探针逐字：ampl=["+60%","+30%","+45%"]，amp600/amp30/amp45 全 true，tagCount=10，isLogin=false，hasWiki=true。服务端 600→+60% 与 miniapp /10 完全一致，无漂移。
- knockback 同理：miniapp reactions.vue:229 击退 {{ r.knockback / 1000 }}，契约 knockbackText(4000)=4px 钉死，双端一致。

结论：本轮重点怀疑的「增伤单位跨端口径不一致」被源码权威注释 + 真浏览器双重证伪，反向权威成立，不立轮。

## §4 观察项 O1（不阻断）

胜率精度跨端口径不一致：miniapp 关卡胜率 Math.round(v.win/(v.win+v.lose)*100) 整数（battles.vue:656，模板 :87）、me 页挑战胜率整数（me.vue:374）；admin 看板 winRate = ((wins/n)*100).toFixed(1) 一位小数（BattlesView.vue:125、DashboardView.vue:363）。同一「胜率」概念两端口径不同，但量级一致（66.7% 四舍五入即 67%）、各端内部自洽、无「统一小数位」正向权威，非 R113 式差 1000 倍单位错误。与 R114-B O1 同一观察项，延续记录，供后续若出统一精度规范时参考。

## §5 截图与 sha256

目录：docs/laiyipao/audits/round115-b-play/screenshots/（全部标注非物理真机）

| 截图 | 尺寸 | sha256 |
| --- | --- | --- |
| admin-wiki-390.png | 390x844 | 37f8a613e58bcc2891154e29f0c292291e0370cd26e6655e124366f57d8dec83 |
| admin-wiki-768.png | 768x1024 | 93e39f79012263df32b448ed08a871ce18b43ecd6ee1c62b245e2b46fddef6c9 |
| admin-wiki-1280.png | 1280x800 | 78b5d742303976ddd1566c0e6938c1b536105a7f856db749ff55992abbe7ae2b |
| mini-reactions-390.png | 390x844 | 7c9b5582b1c8eb95cecb0be552231dc4b09c59192e3c2a3e21fae793e4e9a1f4 |
| mini-reactions-768.png | 768x1024 | 4d89abe7db203cbe5bd0ae1a6ea1939b23ea85acee5f95b9d5eaff3d3f76eafa |
| mini-reactions-1280.png | 1280x800 | f1d635f1fff32ae3ea6e2be0566468a175cbbba52afcdc004a1c15ff3bf81e92 |

亲读：admin-wiki-1280.png 为决定性非空态真实页，表格逐字可见超导 100‰ / 50‰ / 减逆3.0s / 普击伤害 +60%、蒸发 +30%、融化 +45%；mini-reactions-1280.png 为注入未生效的空壳页（见 §6 边界），admin-wiki-390/768 亦为真实页。

## §6 诚实边界

- L1：后端 8080 未起，全部页面由 init-script 合成数据驱动，非真实后端联调。
- L2：miniapp 侧 config 注入三次未生效（agent-browser 常驻 daemon 缓存 AGENT_BROWSER_INIT_SCRIPTS + localStorage 注入限制），mini 三视口为 0/0 空壳页，未能真机坐实 +60% 展示；但 mini 源码 reactions.vue:227 单行 /10 口径与契约 + admin 决定性证据三方一致，缺陷仍可决定性排除。
- L3：admin wiki 首轮因 fetch mock 缺 text() 方法报「/config 尚未加载」，补 text() 后成功，非业务缺陷。
- L4：无「百分比统一小数位」正向权威，胜率精度差异依 R113 同口径先例判断，量级一致故不立轮。

## §7 不重复论证

R108-B（marginalGain 量纲，反向权威不立轮）、R112-B（lyp-text-1 零定义回退色=主文色无差异不立轮）、R114-B（胜率精度偏好差异不立轮）均已裁决同类；本轮 amplify_pct / knockback 单位口径经双端源码 + 真浏览器证伪，属新的独立方向但结论同为反向权威，未重复已立轮主题（R113 场均时长 ms→s 已修且本轮未触碰）。

## §8 卫生

- HEAD=33830cbf206fb420d9fb74ca99826f681531e4d7 全程未变；git status 非 ?? 项 NONE。
- 产出全 UNTRACKED；init 脚本仅回环地址 + 占位口令，零真值。
- auth 五路径（.env / admin/.env.local / deploy/.local.keys / server/.local.keys / miniapp/.env.local）全 ABSENT。
- 自启 dev server / driver job 收尾全部 job_kill；临时脚本清理。
