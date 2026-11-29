# R115 登录输入校验失败红框 · postdeploy 生产构建复查报告

## 1 范围与方法

- 目标：在**生产构建**（非 dev server）上复查 R115 的 `.input-error{border-color:var(--bad)}` 修复——login/verify/signin 三页在校验失败时，输入框外壳从常态描边切换为 `rgb(255, 123, 114)`（`--bad`）红框，且不回退 R107 的 a11y 错误语义与零横溢。
- 产物：`npm run build:h5` 重建，产物目录 `laiyipao/miniapp/dist/build/h5`，入口 bundle `index-DsIWMLaX.js`（sha256 `0da5ed6dda8e2a31ddc639e43544f62770c2ac88f222e57311f9bc0dd72a47a3`，与 QA 轮一致）。本轮提交链见 git log（feat/test/docs/audit/postdeploy 各一批）。
- 三视口：414×896 / 820×1180 / 1440×900（postdeploy 实机宽度），QA 轮为 390/768/1280，故截图 sha 不与 QA 集重合。
- 注入方式：沿用 QA 的 `r115b-init.js`，在**网络层**双 patch `XMLHttpRequest.open/send` 与 `fetch`，并以 `localStorage` 合成 config/wallet/me/token；不依赖 Vue `setupState`，因此生产构建可直接注入，无需 dev server（同 R106/R107/R109/R113 先例）。占位令牌 `r115-qa-placeholder-token`（exp 2099）仅内存态，零真值入库。
- 判据：每页 BEFORE 无 `input-error` 外壳、`aria-invalid=false` → 触发校验失败 → AFTER 出现页面专属错误节点 + 外壳红框 `rgb(255, 123, 114)` + `aria-invalid=true` + `cw=sw` 零横溢 + AX 快照含错误文案。

## 2 三视口逐页证据（9 组全绿）

| 视口 | 页 | 触发 | BEFORE 外壳 | AFTER 错误节点(id / 文案) | AFTER 红框 btc | aria-invalid | 横溢 | 判定 |
|---|---|---|---|---|---|---|---|---|
| 414 | login | 清空两输入 + 点登录 | 无 input-error | login-err / 请填写用户名与口令 | rgb(255, 123, 114) | false→true | cw=sw=414 | PASS |
| 414 | verify | 清空 battle_id + 点取复现信息 | 无 input-error | verify-battle-err / 请输入有效的 battle_id | rgb(255, 123, 114) | false→true | cw=sw=414 | PASS |
| 414 | signin | 填 INVALID-CODE + 点兑换 | 无 input-error | signin-redeem-err / 兑换码无效 | rgb(255, 123, 114) | false→true | cw=sw=414 | PASS |
| 820 | login | 同上 | 无 input-error | login-err / 请填写用户名与口令 | rgb(255, 123, 114) | false→true | cw=sw=820 | PASS |
| 820 | verify | 同上 | 无 input-error | verify-battle-err / 请输入有效的 battle_id | rgb(255, 123, 114) | false→true | cw=sw=820 | PASS |
| 820 | signin | 同上 | 无 input-error | signin-redeem-err / 兑换码无效 | rgb(255, 123, 114) | false→true | cw=sw=820 | PASS |
| 1440 | login | 同上 | 无 input-error | login-err / 请填写用户名与口令 | rgb(255, 123, 114) | false→true | cw=sw=1440 | PASS |
| 1440 | verify | 同上 | 无 input-error | verify-battle-err / 请输入有效的 battle_id | rgb(255, 123, 114) | false→true | cw=sw=1440 | PASS |
| 1440 | signin | 同上 | 无 input-error | signin-redeem-err / 兑换码无效 | rgb(255, 123, 114) | false→true | cw=sw=1440 | PASS |

解析脚本 `.r115-parse.py`（临时、不入库）按 `@@VIEWPORT/@@BEFORE/@@TRIG/@@AFTER/@@AX/@@SHOT` 状态机读取 driver 输出并 `json.loads` 多层解包，输出 `ALL_OK=True COUNT=9`，9 组逐行 `OK=True`。

## 3 红框错误态与 AX 语义

- 红框：三页 AFTER 均坐实 `[class*=input-error]` 外壳存在，且 `borderTopColor=rgb(255, 123, 114)`；login/verify 外壳 `class="inp input-error"` / `"inp flex-1 input-error"`，signin 为 `"code-input input-error"`。toggle 探针（临时移除/加回 class）在 signin 坐实 `changed=true`（有红框 → 无红框 → 有红框），login/verify 因同外壳常驻而 `changed=false`，不影响红框事实。
- AX：每页 AFTER 快照含对应错误文案（login「请填写用户名与口令」/ verify「请输入有效的 battle_id」/ signin「兑换码无效」），错误节点 role=alert（signin 为 status，符合其既有语义），与 R107 的 `aria-invalid`、`aria-describedby` 唯一 id、alert 节点 id 保留三项不变量一致，未回退。
- 正则定位：`.input-error[data-v-...]` 规则三视口均取自真实 `document.styleSheets`，`cssText="border-color: var(--bad);"`，证明红框来自本轮 CSS 修复而非内联样式。

## 4 门禁与 Go

- QA 轮门禁 G1–G7 全 RC0：G1 r115 契约 12/12、G2 r107 契约 13/13、G3 login.test 7/7（含既有 `[Vue warn] Failed to resolve directive: aria-native` 告警，非本轮）、G4 全量 245 passed|1 skipped files / 2284 passed|2 skipped tests、G5 vue-tsc、G6 build:h5、G7 git diff --check。发布轮沿用该结果并重建 H5 确认一致。
- Go 门禁：`go test ./internal/domain/... -run "TestNoInfraIdentifiersInRepo|TestNoRealSecretsInRepo"`（workdir `laiyipao/server`）RC0——`TestNoInfraIdentifiersInRepo` PASS 8.22s(cached)；`TestNoRealSecretsInRepo` **SKIP 非 PASS**（`secrets_leak_test.go:182` 读不到 `.local.keys`，守卫未执行）。本轮为纯 miniapp CSS 改动，Go 服务端不涉及，如实标注不适用亦已跑。

## 5 截图 sha256（9 张 pd 图，UNIQUE 9/9，与 QA 9 图交集 0）

| 文件 | sha256 |
|---|---|
| pd115-login-414.png | 8b0d5242c2372864b96bf2c880b1a8802c6d6abf6ce0ecf973ee3c6c9d009f71 |
| pd115-login-820.png | affd66d98d5c973efbbcc32df4ebc23f72d2f5a3bb4bf726f9060196806ecc49 |
| pd115-login-1440.png | dfd7ae84984410c0bfea3aa222d71447ee7106217538a3c66e3081c5fe89f02d |
| pd115-verify-414.png | 2a202f553753c9ed7b4c07c0563a2622f8924bbba794900865aeb38e7e365b22 |
| pd115-verify-820.png | 5da0698c71e931b29410236cffc678e96fa653bd7c5ed3049b694492ddd416f9 |
| pd115-verify-1440.png | ae982945f666a0967c1ca08a3c233809cb6800a02ea4f881ad4fc796f282d643 |
| pd115-signin-414.png | 83236b634d5ce3f9454e5e7c5a968b43459da77eed1807bb19bc0e3db09d653e |
| pd115-signin-820.png | 27b354efcda68ecf1e209b7a8c44c90b5e4829a90df6c2199a34e12150356e82 |
| pd115-signin-1440.png | f07331331746c2b597f97545937d2b8c20adb19a9e1a0d0ccc7c60c6395f1591 |

9 张 pd 图 sha 互不相同（UNIQUE 9/9），且与 QA 9 图（r115-*.png，390/768/1280 视口）无任何重叠。
亲读 2 张非登录页：`pd115-verify-820.png`（战绩验真页，AI 复核提示「复现信息尚未到位」、底部 battle_id 输入卡）/ `pd115-signin-1440.png`（签到页，NaN% 合成产物、七日签到已完成）。

## 6 诚实边界

- 后端 8080 未启动：全部响应由 init-script 在网络层合成，占位令牌零真值；未做真实后端登录/兑换闭环。
- **探针局限**：QA 的 `probe.js` 中 `errMsg` 字段硬编码为 `document.getElementById("login-err")`，因此 verify/signin 页该字段天然返回 `null`——这是探针局限，非实现缺陷。本轮解析改用各页**专属错误节点**（id + 文案 + role）判定，三页错误态均由 DOM/AX 真实坐实；报告表格中的错误文案来自 alerts 数组而非 errMsg 字段。
- signin 红字颜色不在本轮范围（QA 终审 L4）：本轮只验红框 `rgb(255,123,114)` 与错误节点文案，不验 signin 错误文本颜色。
- `signin-1440` 的 `NaN%` 为合成 profile 的产物（QA 终审 L7 已标注），非本轮回归；红框输入框在 820/1440 截图 viewport 下方折叠区，截图未必可见，但 DOM 探针与 AX 快照已坐实。
- 截图亲读 2/9；postdeploy 视口（414/820/1440）与 QA 视口（390/768/1280）不同，故截图 sha 不可与 QA 直接比对，仅各自 UNIQUE 校验。
- `TestNoRealSecretsInRepo` 为 SKIP 非 PASS，见第 4 节。

## 7 结论与 hygiene

- 结论：R115 在**生产构建**三视口三页 9 组全部坐实红框错误态且未回退 a11y 语义与零横溢，**PASS**。
- hygiene：终态 `HEAD` 与远端 `opt1000/laiyipao-ai-refactor` 一致，`AB=0/0`、工作树 clean、`git diff --check` RC0、tracked data/=0；`.gitignore` 707 行（R115 四规则 704–707 拦两侦察 data/ 与 QA/postdeploy data/），auth 八路径（`.env`/`.env.local`/`.env.local.keys`/miniapp/admin/deploy/server 各 `.local.keys`）全 ABSENT；本轮 `data/`（含 driver/脚本/解析产物）由 `.gitignore` 拦截不入库，临时 `.r115-*` 脚本不入库。
