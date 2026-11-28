# R118 R14 对比弹层 dialog 键盘闭环 · postdeploy 生产构建复查报告

## 1 范围与方法

- 目标：在**生产构建**（非 dev server）上复查 R118 的 R14 对比弹层 dialog 语义与键盘闭环——battles/reactions 两页点开对比弹层后坐实 `role=dialog` / `aria-modal=true` / `aria-label`，弹层内 2 个可聚焦按钮（取消 / 确认替换），焦点可用 JS 移入弹层并命中 `.r7-btn`，ESC / 取消 / 点遮罩三种关闭路径生效，正向 6×Tab 与 Shift+Tab 不逃逸弹层，且零横溢、非登录页。
- 产物：`npm run build:h5` 重建，产物目录 `laiyipao/miniapp/dist/build/h5`，入口 bundle `assets/index-6aYmVTsB.js`（sha256 `751b2f7f200aa65e99cce0e43fccbea442c92808cb67337b7c55bf1becb6c9e8`，与 QA 轮一致）。本轮提交链见 git log（feat/test/docs/audit/postdeploy 各一批）。
- 三视口：414×896 / 820×1180 / 1440×900（postdeploy 实机宽度），QA 轮为 390/768/1280，故截图 sha 不与 QA 集重合。
- 注入方式：沿用 QA 的 `r118-init.js`，在**网络层**双 patch `XMLHttpRequest.open/send` 与 `fetch`，并以 `localStorage` 合成 config（含 skills/equipment/reactions/advice action/battles/wallet/me）；不依赖 Vue `setupState`，因此生产构建可直接注入，无需 dev server（同 R106/R107/R109/R113/R115 先例）。占位令牌 `r118-qa-placeholder-token`（exp 2099）仅内存态，零真值入库。
- 判据：每页点开弹层后 probe 读 mask 的 role/ariaModal/ariaLabel/title/focusables/activeInMask/cw/sw/hOverflow/isLogin；AX 快照含 dialog + 取消 + 确认替换；关闭路径因 Vue 异步渲染存在**同步时序假象**（同步读 mask 仍为 true），一律以关闭后延迟 1s 的 probe `cmpExist=false` 为准。

## 2 三视口逐组证据（6 组全绿）

| 视口 | 页 | dialog 语义 | 可聚焦按钮 | AX | 焦点移入 | ESC 关闭 | 关闭后焦点 | 零横溢 | 判定 |
|---|---|---|---|---|---|---|---|---|---|
| 414 | battles | role=dialog / aria-modal=true / aria-label=当前 vs 推荐·确认替换 | 2（取消+确认替换） | dialog+取消+确认替换 | UNI-TEXT .r7-btn inMask=true | 延迟 cmpExist=false | BODY（UNI-TEXT focus 不生效） | cw=sw=414 | PASS |
| 414 | reactions | 同上 | 2 | 同上 | 同上 | 同上 | BODY | cw=sw=414 | PASS |
| 820 | battles | 同上 | 2 | 同上 | 同上 | 同上 | BODY | cw=sw=820 | PASS |
| 820 | reactions | 同上 | 2 | 同上 | 同上 | 同上 | BODY | cw=sw=820 | PASS |
| 1440 | battles | 同上 | 2 | 同上 | 同上 | 同上 | BODY | cw=sw=1440 | PASS |
| 1440 | reactions | 同上 | 2 | 同上 | 同上 | 同上 | BODY | cw=sw=1440 | PASS |

解析脚本 `.r118-parse.py`（临时、不入库）按 `@@VIEWPORT/@@OPEN/@@AX/@@FOCUS_FIRST/@@PROBE_FOCUS/@@ESC/@@PROBE_ESC/@@FOCUS_LAST/@@SHIFT_FROM_LAST/@@TAB_FWD/@@CANCEL/@@MASK_CLICK/@@PROBE_CLOSED` 状态机读取 driver 输出并多层 `json.loads` 解包，另对独立 cancel-verify 输出按序取 OPEN/CPROBE，输出 `ALL_OK=True COUNT=6`，6 组逐行 PASS 且无失败判据。

## 3 焦点循环与三种关闭路径

- 焦点移入：6 组 `focus-first.js` 均坐实 `ok=true`、`tag=UNI-TEXT`、`cls=r7-btn`、`inMask=true`；`PROBE_FOCUS` 的 `activeInMask=true` 与 `activeCls=r7-btn` 一致。
- Tab 陷阱：`focus-last.js` 落在末按钮（`inMask=true`），`press Shift+Tab` 后 `tab-read` 的 `inMask=true`（末→首循环）；`focus-first.js` 回到首按钮后连续 6×`press Tab`，`tab-read` 全部 `inMask=true` 且 `focusin` 序列 ≥2 条，均未逃逸弹层回到背景控件。
- ESC：`esc-mask.js` 在 document 与 mask 双 dispatch `KeyboardEvent Escape`；同步 `maskAfterEscape=true` 为 Vue 异步时序假象，延迟 1s 的 `PROBE_ESC` 坐实 `cmpExist=false`。
- 取消：`.r7-btn` 首个按钮（文本「取消」）点击，同步 `maskAfterCancel=true` 同为假象，独立 `cancel-verify.sh` 以独立 session 重跑后延迟 `CPROBE` 坐实 `cmpExist=false`（6 组）。
- 遮罩：`mask-click.js` 点 mask 关闭，同步 `maskAfterClick=true` 为假象，延迟 `PROBE_CLOSED` 坐实 `cmpExist=false`。
- 两步确认：QA 轮已坐实「打开只预览、点确认替换走写入失败分支保留原配置并提示请重试」，本轮 postdeploy 复用同注入路径，未重复触发成功写入分支。

## 4 门禁与 Go

- QA 轮门禁 G1–G8 全 RC0：r118 契约 18/18、R112 契约 18/18、R7/R103/R73 回归 33/33、全量 246 files|1 skipped / 2302 tests|2 skipped、vue-tsc、build:h5、git diff --check；发布轮沿用该结果并重建 H5 确认一致。既有 stderr 告警（build.attacker 缺失 / Failed to resolve directive aria-native）非本轮引入。
- Go 门禁：`go test ./internal/domain/... -run "TestNoInfraIdentifiersInRepo|TestNoRealSecretsInRepo"`（workdir `laiyipao/server`）RC0——`TestNoInfraIdentifiersInRepo` PASS 8.22s(cached)；`TestNoRealSecretsInRepo` **SKIP 非 PASS**（`secrets_leak_test.go:182` 读不到 `.local.keys`，守卫未执行）。本轮为纯 miniapp vue 改动，Go 服务端不涉及，如实标注不适用亦已跑。

## 5 截图 sha256（6 张 pd 图，UNIQUE 6/6，与 QA 6 图交集 0）

| 文件 | sha256 |
|---|---|
| pd118-battles-414.png | 4dc3b00f8799b3f6ec09dcc4010a87e4e5ccd66b3a603b7b48fc436536afd91a |
| pd118-battles-820.png | b0c277299f5c2ca1ea2485b01b061c36272ff308598a272ccdac9f5ed5d00870 |
| pd118-battles-1440.png | 90a53e9cf223f02fc8a0674f14286193d2f52c227f5d393362094d9152c3edc4 |
| pd118-reactions-414.png | 410be9b3c0fc6725b1128076f0d48bf4a53179b940978b99efcdc52ee29c0195 |
| pd118-reactions-820.png | 8d21a4815c2b59bcce7b7068fc93008aabf7e196c0f686ecc1bbe7e9b280e7c9 |
| pd118-reactions-1440.png | 61ceb18bece4e7d6b5eea86096faa0443aac99a8057950096bed45fc137bb5fe |

6 张 pd 图 sha 互不相同（UNIQUE 6/6），且与 QA 6 图（r118-*.png，390/768/1280 视口）无任何重叠。
亲读 3 张非登录页：`pd118-battles-414.png`（我的战报页，对比弹层展开，标题/当前冰锥→推荐焰击/每波伤害 1000→1500/依据 /config v1/取消+确认替换按钮）/ `pd118-reactions-820.png`（反应图鉴页，同弹层展开态）/ `pd118-battles-1440.png`（我的战报页桌面视口，居中弹层展开，非空壳）。

## 6 诚实边界

- 后端 8080 未启动：全部响应由 init-script 在网络层合成，占位令牌零真值；未做真实后端配置写入闭环。
- 焦点移入/归还落 BODY：H5 UNI-VIEW 无 tabindex、UNI-TEXT 的 focus() 不生效，nextTick focus 根 view 不生效，弹层打开时 `activeTag=BODY`、关闭后焦点落 BODY——按 R103 先例由契约静态守，不冒充 PASS；本轮用 JS `element.focus()` 坐实「焦点可移入弹层并命中 .r7-btn」的运行时部分。
- 同步时序假象：CANCEL / MASK / ESC 三路径同步读 mask 仍为 true（Vue 异步渲染），一律以延迟 1s probe 的 `cmpExist=false` 为准；未以同步返回值冒充关闭成功。
- Tab 初始 BODY：弹层打开时焦点不在弹层内，直接 Tab 先经背景控件；本轮按 QA 同路径先 JS focus 入弹层再坐实 Tab/Shift+Tab 循环。
- 成功写入分支未触发：QA 与 postdeploy 均只走写入失败分支（保留原配置请重试），未坐实成功替换后的配置回显。
- 改前基线引用 recon 未重做 A/B；AX 证据为 snapshot 文本而非 AX 树 API 直接读取；真实鼠标坐标准确点中遮罩边缘未坐实，以延迟 JS click 复核。
- 截图亲读 3/6；postdeploy 视口（414/820/1440）与 QA 视口（390/768/1280）不同，故截图 sha 不可与 QA 直接比对，仅各自 UNIQUE 校验。
- `TestNoRealSecretsInRepo` 为 SKIP 非 PASS，见第 4 节。

## 7 结论与 hygiene

- 结论：R118 在**生产构建**三视口两页 6 组全部坐实 R14 对比弹层 dialog 语义、2 个可聚焦按钮、AX 语义、焦点移入与 Tab 陷阱、ESC/取消/遮罩三种关闭路径、零横溢与非登录页，**PASS**；焦点初始落 BODY 与关闭归还 BODY 的环境限制按 R103 先例由契约静态守，不冒充 PASS。
- hygiene：终态 `HEAD` 与远端 `opt1000/laiyipao-ai-refactor` 一致，`AB=0/0`、工作树 clean、`git diff --check` RC0、tracked data/=0；`.gitignore` 711 行（R118 三规则 708–711 拦 recon 与 QA/postdeploy 的 data/），auth 路径全 ABSENT；本轮 `data/`（含 driver/脚本/解析产物/pd-summary）由 `.gitignore` 拦截不入库，临时 `.r118-*` 脚本不入库。
