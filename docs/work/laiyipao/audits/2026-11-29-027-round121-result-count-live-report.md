# R121 QA 报告：七页结果数实时播报语义（result-count aria-live=polite + role=status）

- 轮次：R121 · 任务来源：captain 直接消息（无共享 task id）
- QA 身份：same-route-qa · 日期：2026-11-29
- 工作目录：D:/WORKSPACE/fakeToys/.agents/worktrees/dsh-d0bc4721-3248
- 基线 HEAD：d1810c62ebddab5a070a603a8e0c528dd5149a3f（全程未变）
- 工具：agent-browser 0.41.1 真 Chromium；三视口 390×844 / 768×1024 / 1280×800
- 改点：七页 result-count 开标签补 aria-live=polite role=status（announcements 保留 v-if 前缀），各 +1/-1 行纯展示层

## 1. 七条验收结论

| # | 验收项 | 结论 | 证据 |
|---|--------|------|------|
| ① | DOM 每页 result-count 逐页三视口 aria-live=polite + role=status | PASS | 21/21 组合 n=1、role=status、live=polite（见 §3）；announcements-768 首跑 about:blank 已补测坐实 |
| ② | AX 至少 2 页完整 snapshot 坐实 status 节点与结果数文本 | PASS | announcements + skills 两页三视口完整 snapshot，均见 - status 下 StaticText 结果数（见 §4） |
| ③ | 动态播报至少 1 页模拟筛选使结果数变化 | PASS（1 页坐实） | enemies 768：before 显示 2 / 共 2 条 → after 显示 0 / 共 2 条，changed=true（见 §5） |
| ④ | 零横溢 / 非登录页每组合 | PASS | 21/21 组合 cw=sw、hOverflow=false、isLogin=false（见 §3） |
| ⑤ | 截图每组合落盘 + sha256 表 + ≥2 张非登录页亲读 | PASS | 21 图 sha256sum 实测 UNIQUE 21/21（见 §7）；亲读 announcements-768 / skills-1280（见 §8） |
| ⑥ | 门禁 G1-G6 全 RC0 | PASS | G1 12/12、G2 50/50、G3 全量 2337t、G4-G6 RC0（见 §6） |
| ⑦ | hygiene 全绿 | PASS | HEAD 未变 / 零真值 / auth 五路径 ABSENT / 自启 job 回收（见 §9） |

verdict = pass（七条全部坐实）。

## 2. 方法与合成边界

- 后端 8080 未起（P8080=000），全量 init-script 合成：patch XMLHttpRequest.open/send + fetch，直接返回合成响应（setTimeout 30ms 触发 onreadystatechange/onload），零真实网络请求。
- 合成数据：cfg version r121-qa-v1（1 关 + 2 敌 + 2 技能 + 2 装备 + 2 宝石 + 2 皮肤 + 1 mastery + 2 反应 + 1 章节 + rating_weights 五维各 20 + score_rules 三小数），announcements 3 条 QA 公告，/me/reaction 1 条影响项。
- 占位令牌 lyp_token=r121-qa-placeholder-token（exp 2099）仅 localStorage 内存注入，零真值入库。
- 每页 open 带 init-script 后重新 set viewport（历史坑：open 会重置 viewport 为 1258）。

## 3. 三视口 × 七页 DOM 实测（21 组合）

统一判据：result-count 元素 n=1、role=status、aria-live=polite、cw=sw、hOverflow=false、isLogin=false。

| 页面 | 390×844 | 768×1024 | 1280×800 | 结果数文本 |
|------|---------|----------|----------|-----------|
| announcements | status/polite/sw390 | status/polite/sw768 | status/polite/sw1280 | 共 3 条公告 |
| enemies | status/polite/sw390 | status/polite/sw768 | status/polite/sw1280 | 显示 2 / 共 2 条 |
| equipment | status/polite/sw390 | status/polite/sw768 | status/polite/sw1280 | 显示 2 / 共 2 条 |
| gems | status/polite/sw390 | status/polite/sw768 | status/polite/sw1280 | 显示 2 / 共 2 条 |
| reactions | status/polite/sw390 | status/polite/sw768 | status/polite/sw1280 | 显示 2 / 共 2 条 |
| skills | status/polite/sw390 | status/polite/sw768 | status/polite/sw1280 | 显示 2 / 共 2 条 |
| skins | status/polite/sw390 | status/polite/sw768 | status/polite/sw1280 | 显示 2 / 共 2 条 |

21/21 PASS。announcements-768 首跑因 init-script 导航时序落到 about:blank（sw=1258、n=0），用 fix-ann768.sh 补测后坐实 n=1/status/polite/sw768/共 3 条公告，并覆盖重截对应截图。

## 4. AX 完整 snapshot 证据（2 页）

- announcements 768：完整 accessibility snapshot 见 `- status` 节点，其下 `- StaticText 共 3 条公告`；结果数纳入播报语义，非仅 DOM 属性。补测 768 与 trial 768 均一致。
- skills 768：完整 snapshot 见 `- status` 下 `- StaticText 显示 2 / 共 2 条`（另有空态 status 与筛选 generic status，本轮改点只针对 result-count 节点）。
- 证据文件：data/ax-announcements-{390,768,1280}.txt、data/ax-skills-{390,768,1280}.txt、data/trial-out.txt。

## 5. 动态播报（enemies 768 坐实）

- 单 eval 内完成读前 → 输入 → 等 Vue 更新 → 读后，避免多次 eval 往返的 window 时序丢失。
- 在搜索框填 ZZZ不存在 并派发 input：before=显示 2 / 共 2 条 → after=显示 0 / 共 2 条，changed=true，cw=sw=768。
- 语义：aria-live=polite + role=status 的 result-count 节点文本随筛选变化更新，AX 播报语义由该节点承担（AX 动态播报本身为语义推断，H5 无屏幕阅读器实测；DOM 文本更新已坐实）。
- 诚实边界：skills 页同型动态验证的 dyn-once-skills.txt 输出为空（浏览器往返时序导致），未作独立证据；验收③以 enemies 单页坐实为准。

## 6. 门禁（全 RC0，独立实跑）

| 组 | 命令 / 项 | 结果 | RC |
|----|-----------|------|----|
| G1 | r121ResultCountLive.contract.test.ts | 12 passed (12) | 0 |
| G2 | r61FormA11y + r101SemanticA11y + r104LoadingA11y + r120FilterChipKeyboard 四回归 | 50 passed (50) | 0 |
| G3 | 全量 vitest | 248 files passed|1 skipped (249) / 2337 tests passed|2 skipped (2339) | 0 |
| G4 | vue-tsc --noEmit | 无错 | 0 |
| G5 | build:h5（uni build） | Build complete | 0 |
| G6 | git diff --check | 仅 .gitignore CRLF warning（非错） | 0 |

证据：data/gates-out.txt（GATES_DONE）。G6 的 LF→CRLF warning 为 Git 换行提示非错误。

## 7. 截图 sha256sum（21 图，落盘实物实测）

| 文件 | sha256 |
|------|--------|
| r121-announcements-390.png | 0a6c405ed6f9d12a4fdf61ff45dd4fa6bca287737a9df7b2c11cd12126a617e7 |
| r121-announcements-768.png | 3d4eb24d4863ddeed554d22f0b86118febd365abcde82cb73e1a8f5d3150d875 |
| r121-announcements-1280.png | 34e437b9bf77eac0afaefe693e151ecc6d9ed76f4fe327c8c547d10464f15da3 |
| r121-enemies-390.png | bed904fc2adf2b5b6a502a1afe5a2aef948b95cf30631d184f14321e339ea571 |
| r121-enemies-768.png | a2170fa5c47aa4f9f91642bc5005ca0e2992df11cab776776b9747dae3e9b62f |
| r121-enemies-1280.png | ea4b34a49522b5028938f19e0bfb4cd08620788fb6eb79595ba11b75498958da |
| r121-equipment-390.png | 81a259f184617bff3925679a3f83f4eb66c9f55f21fa2661448407e2c9592cab |
| r121-equipment-768.png | 84b39307247562d647b96b9498c731aa904234890df47c0beeb5a435ece886f9 |
| r121-equipment-1280.png | 0c9581c4755d0cbf38f9b805f160af0185db9ef75903cfa7483a0264e3a6d31f |
| r121-gems-390.png | 8b96bf03a45893f53e81a6c1b24d0dd794d4dddf2eecc6ad5360e2073067eee4 |
| r121-gems-768.png | 15120fa62894aa375d9440f760ae6db540b62249ee47630a3e79571fd428ac0a |
| r121-gems-1280.png | be96351bef786c64e6c041ce939bf4f9cdbfbc3f5b4fb908c47b8c53141eb6a7 |
| r121-reactions-390.png | f169cb54e0a7a7b4874e42fefa07a02191b5dcb7ee5fd1b5b5c0b6ed2efe5170 |
| r121-reactions-768.png | 747239389850c68ddd272250b1ac769f3cdf1bfd8d69b9a4a30e545aab7c75a9 |
| r121-reactions-1280.png | 7f1d714cd86ff565a8fbcde1d589eb8f20a5e6ec6edcfe741dbc842f4e199b54 |
| r121-skills-390.png | d1655d32df17e750f0d3981c350b3bd210f76d9d805f89759d1ee6ed7c160afb |
| r121-skills-768.png | 5ad82fab9648185307ac6170660e6556c26071f7cd992c5e84daeff4b4a6e54c |
| r121-skills-1280.png | a106bc195708480951214b59f278e803ae08d1bc07a7656fb7f1a45444ebafe4 |
| r121-skins-390.png | 92cf66abbe9b79826cf39568236a06946b69cc665e5da3dd4cc7e25f93c7a69b |
| r121-skins-768.png | 8e8c15f5d659c7dcf31084de3b74e8d184db3d43653b16e35f9575f5ce021383 |
| r121-skins-1280.png | 3162fcdec4c66c46e4aa6b08e6073ebd9d3ce49f6868f540e3d07f820167225c |

UNIQUE 21/21，逐字与落盘实物一致（队长可用 ops_stat revision 机器比对）。

## 8. 非登录页亲读（2 张）

- r121-announcements-768.png（768×1024，225968B）：公告页，AI 公告摘要卡下方可见 共 3 条公告 结果数行 + 全部/近7天/近30天 筛选，非登录页；视觉与探针/AX 一致。
- r121-skills-1280.png（1280×800，138754B）：技能图鉴页，元素筛选胶囊（全部2/焰/冰/电/毒/动能）+ 真实收益预估卡 + AI 建议，非登录页；视觉与探针一致。

## 9. 改前基线对照与诚实边界

- 改前：七页 result-count 开标签裸属性（缺 aria-live/role），契约 RED 阶段 7 缺口 failed|5 不变量 passed 坐实缺口。本轮真浏览器坐实 21/21 补属性到位。
- 本轮未重做改前真浏览器 A/B 对照（引用契约 RED 与 SPEC 基线）；改动为纯属性补全，零视觉像素变化。
- 权威：2026-11-22-001-ai-visual-system.md:209-214（§1B.2.5 FilterBar）要求结果数 aria-live=polite；admin 九视图正面范式（多数并带 role=status）。
- 静态回归：tokens.css:14/15/16 三锚点（lyp-tokens-v1 / lyp-tokens-v3-r3 / lyp-tokens-r6）在；七页业务零 --r121-（grep NO_MATCH）；七页 result-count 开标签全含 aria-live=polite + role=status（ops_grep 逐行核实 7/7）。
- 诚实边界汇总：①后端未起全合成；②AX 完整 snapshot 覆盖 2 页（announcements/skills），其余 5 页 DOM 属性坐实；③动态播报 1 页（enemies）坐实 DOM 文本更新，AX 播报为语义推断；④announcements-768 首跑 about:blank 已补测；⑤skills 页动态播报往返输出缺失未作证据；⑥G3 的 2 skipped 与 G6 的 CRLF warning 如实标注。

## 10. hygiene

- HEAD=d1810c62ebddab5a070a603a8e0c528dd5149a3f 全程未变。
- tracked diff 仅 M .gitignore + M 七页 vue（全为预期实施），本 QA 唯一入库写域仅本报告 REPORT.md；data/ 由 .gitignore 拦、screenshots/ 为 UNTRACKED。
- auth 五路径全 ABSENT（.env / laiyipao/admin/.env.local.keys / laiyipao/deploy/.local.keys / laiyipao/server/.local.keys / laiyipao/miniapp/.env.local）。
- 零真值：占位令牌仅 localStorage 内存注入，报告与脚本无密钥/域名/IP/个人路径。
- 自启 H5 server job（bash-da41fc8fea6f4133）在收尾 kill 并复验 P5174=000。
