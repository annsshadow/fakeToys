# R115-A 视觉/交互维度自由侦察报告

- 任务：t348 / attempt `3fe7474f-ef11-40f1-91e6-3941f60d3fd5`
- 角色：design-reviewer-wb（独立终审口径）
- 基线 HEAD：`33830cbf206fb420d9fb74ca99826f681531e4d7`（全程未变，tracked=0）
- 工作根：`D:/WORKSPACE/fakeToys/.agents/worktrees/dsh-d0bc4721-3248`
- 方法：静态走查十方向 + 真 Chromium（agent-browser 0.41.1）三视口 390/768/1280 坐实；后端 8080 未起，用 init-script 合成占位（零真值）；截图逐张 sha256sum；亲读 3 张非登录/登录页。

## 0. 裁定结论

**立轮 1 项**：`login.vue` 错误态 `input-error` 是「死 class」——两个输入框绑定了 `:class="{ input-error: !!errMsg }"`，但 login.vue 的 `<style scoped>` 与全局 CSS 均**无任何** `.input-error` 规则消费它；同仓 `verify.vue` / `signin.vue` 均定义了红色错误态规则。属于「空态/错误态视觉一致性 + 表单控件视觉状态 + 跨页组件复用一致性」三维交汇的真实缺陷，四条件全中。

其余九方向均不立（见 §5 全表）。另列 1 观察项 OBS-1（mastery 横滚 chip 溢出无渐隐提示）。

## 1. 四条件裁定表（立轮候选）

| 条件 | 判定 | 证据 |
|---|---|---|
| ① 真实缺陷可感知 | 成立 | CSSOM 探针 `PROBE-error.log`：login 三视口 `inputErrorRules=[]`；`PROBE-visual.log` 给可见 `uni-input.inp` 加 `input-error` 后全部 `changed=false`（border/placeholder 均无变化）。阳性对照 verify 三视口有 `.input-error[data-v]{border-color:var(--bad)}`，加 class 后 placeholder 由灰 `rgb(150,160,173)` 变红 `rgb(255,123,114)=--bad`（`changed=true`）。同一错误态，verify 有红色反馈、login 完全没有。 |
| ② 权威口径明确 | 成立 | `2026-11-22-001-ai-visual-system.md:735` 危险色 `--bad`（独立火橙，红才是错误）；`:738-739` 历史故障「同一个橙既当主按钮又当错误，红色警示不醒目。已修复，严禁回退」；`:805` 错误反馈 360ms shake；`:521` 错误态须与成功态一致。同仓正面范式 `verify.vue:592-595` `.input-error { border-color: var(--bad); }`、`signin.vue:675-678` `.code-input.input-error { border-color: var(--bad); }`。无反向权威。 |
| ③ 修复目标一致唯一 | 成立 | login.vue 绑定意图明确（`!!errMsg` 驱动），缺的只是对应 CSS 规则；唯一改法＝照 verify 范式在 login scoped style 补一条 `.input-error` 红色规则。不涉令牌、不改模板、不改语义。 |
| ④ 可复现坐实 | 成立 | 三视口（390/768/1280）×CSSOM 规则枚举×加 class 前后 computed 对比，6/6 组合一致；静态 grep 全仓佐证（login.vue 无定义、common.css 零命中、verify/signin 有定义）。 |

## 2. 候选精确改点

- 文件：`laiyipao/miniapp/src/pages/login/login.vue`
- 位置：`<style scoped>` 块内（现 :199 起至 :289，其中有 `.inp` 定义 :265、border :271），建议紧邻 `.inp` 规则之后。
- 改法（照 `verify.vue:592-595`）：
  ```css
  /* R115 校验失败输入框红色反馈（此前 input-error 是死 class，无规则消费） */
  .input-error {
    border-color: var(--bad);
  }
  ```
- 说明：模板 :40 / :54 的 `:class="{ input-error: !!errMsg }"` 保留不动；错误文本 :93 已有 `color: var(--bad)` 红字，本改动补齐输入框本身的红色视觉反馈，与 verify/signin 拉齐。
- GREEN 轮验收须真浏览器坐实：触发空提交或失败登录后，用户名/口令输入框出现红色反馈（computed border-color 或 placeholder 走 `--bad`）；并锁 verify/signin 范式不回退。

## 3. 与既有轮次不重复论证

- **R107（表单错误 a11y）**：只查 `aria-invalid`/`aria-describedby` 语义盲区，报告 :71 明确写「错误文本视觉已正确呈现，缺陷仅在屏幕阅读器通道」，且视觉只看了 verify 页未看 login，**从未发现 login 的 input-error 是死 class**。本轮补的是视觉层意图-实现断层，独立于语义层。
- **R111（--accent-ink 令牌真源）**：查的是全局令牌缺失（token 在 `:root` 零定义却被消费）；本轮是组件内 scoped 规则缺失（class 绑定了却无任何 CSS 消费），对象与层级不同。
- **R98–R114 视觉轮次**：覆盖键盘三件套、loading a11y、触摸目标、focus-visible、reduced-motion、按压反馈、对比度、时间/单位格式化等，均未做「表单控件视觉状态跨页一致性」走查。
- 结论：本轮维度（错误态输入框视觉反馈缺失）在 R98–R114 无覆盖，有独立价值。

## 4. 权威引用

| 出处 | 条款 |
|---|---|
| `2026-11-22-001-ai-visual-system.md:735` | 危险色 `--bad`，独立于火橙，红才是错误 |
| `2026-11-22-001-ai-visual-system.md:738-739` | 历史故障：橙兼主色与错误色，红色不醒目，已修复严禁回退 |
| `2026-11-22-001-ai-visual-system.md:805` | 错误反馈 360ms ease-in-out（miniapp `.shake` + `:key` 重播） |
| `2026-11-22-001-ai-visual-system.md:521` | 空态/加载态/错误态与成功态一致，避免布局跳动 |
| 同仓 `verify.vue:592-595` | `.input-error { border-color: var(--bad); }` 正面范式 |
| 同仓 `signin.vue:675-678` | `.code-input.input-error { border-color: var(--bad); }` 正面范式 |

## 5. 十方向全表裁定

| 方向 | 裁定 | 依据 |
|---|---|---|
| 卡片信息层级 | 不立 | 静态走查无错位/遮挡，权威无强制口径，无一致修复目标 |
| 列表分组 | 不立 | 各页分组有场景注释，无感知缺陷 |
| 长文本截断 | 不立 | `text-overflow:ellipsis` 30+10 处广泛一致；`index.vue:1169` 注释说明折叠用 `-webkit-line-clamp`，无缺口 |
| 空态/错误态视觉一致性 | **立轮** | 见 §1–§4 |
| 动效协调性 | 不立 | 权威 §4 时长表全有实现（按压 `.tap:active`、入场 `page-in`、错误 `shake` 360ms、列表 `stagger-in`），reduced-motion `common.css:1110` |
| 焦点环视觉 | 不立 | `:focus-visible` 全局 `common.css:914`，R96_B/R99_B 已覆盖 |
| 图标/emoji 一致性 | 不立 | grep 45 处 emoji 均为源码注释里的 ⚠️，非 UI 呈现；Icon/DefIcon 已组件化 |
| 表单控件视觉状态 | **立轮** | 同 §1–§4（login input-error 死 class） |
| 跨页组件复用一致性 | **立轮** | verify/signin 有 input-error 规则而 login 无，即本轮候选；其余一致 |
| 滚动区域(scroll-view)体验 | 不立（列 OBS-1） | mastery 390/768 真溢出（sw 542/1052 > cw 365/511）且无渐隐提示，但权威未规定横滚提示、修复目标不唯一（渐隐/箭头/显示 scrollbar 多解），②③不成立 |

## 6. 真浏览器坐实明细

- H5 静态 dist `127.0.0.1:5201`，init-script 合成 config/token/config 占位（family×8、chapter×10 触发横滚，零真值）。
- `PROBE.log`（mastery/stage×3 视口）：全部 `isLogin=false`、`cw===sw`（页面零横溢）；mastery 390 `uni-scroll-view-scrollbar` 容器 `cw=365 sw=542`，768 `cw=511 sw=1052`，1280 `cw=536 sw=536`（不溢出）；stage 三视口 `sw=cw`（10 章占位在此布局下恰好不溢出）。`fades=[]` 无渐隐提示元素。
- `PROBE-error.log`（login/verify×3 视口）：login `inputErrorRules=[]`；verify `inputErrorRules=[{.input-error[data-v],border-color:var(--bad)}]`。
- `PROBE-visual.log`（390）：login 可见 `uni-input.inp` 加 `input-error` 前后 border `rgb(42,53,71)|1px` 全部不变（changed=false）；verify placeholder `.ph` 由 `rgb(150,160,173)` 变 `rgb(255,123,114)`（changed=true）。
- 亲读截图：`mastery-390.png`（非登录页，专精页，横滚 chip 最右「AI」被裁切）、`stage-768.png`（非登录页，关卡页）、`err-verify-390.png`（战绩验真页基线）——均确认非登录/非空白页。

## 7. 截图 sha256（12 张）

| 截图 | sha256 |
|---|---|
| err-login-1280.png | `f45e9ad754d5eaa525d8c91114eedb10659f915b8d5fc08739a7012c3c18d7b3` |
| err-login-390.png | `662ee5ef1b46fb34df011d38326bcae608f6c03f5579840f7e753e0e7a390665` |
| err-login-768.png | `666a023f874a88c733f85070f320df55976af7ff71daed40a013c9b63eedef77` |
| err-verify-1280.png | `9783e1edfa380635bc73f72f166f4c62ab7d5add6b22fc5c368ec2d0acbff33b` |
| err-verify-390.png | `db8e5ee6bd29f2ceb11447379fd4e119030e583d787401d85c47e147aa8941b0` |
| err-verify-768.png | `1c95431fad2f1b3702500079428ced9997c3772e82ca04e0945c3a87ec680ead` |
| mastery-1280.png | `0b53bf7067c2fc4826f077b34d483c987bc0851b456a84a4e5da222ae8d4e348` |
| mastery-390.png | `ccf8370a1a52cafd3cfd9b11732129a6a2cb83bc3216574026e835a31320a486` |
| mastery-768.png | `587dbc09bebd2c960718aae0f7696d7ab978228fad25206651d913a52d8cdeeb` |
| stage-1280.png | `2087b2abe9e8feea3d8954daa8473f47d030e91f518d88166b931525453ab3f4` |
| stage-390.png | `0b00c667fb7d8fcc385adf0bb3532cd5e41186bc96be77131e87fd649cfeeb83` |
| stage-768.png | `6793b9aacc6f14b57a3f41158b6de905cda3300451cef99d6d76fe422e27d93c` |

## 8. 诚实边界

- 数据由 init-script 合成（family/chapter/token 占位），但缺陷在 DOM/CSSOM 结构层，与真实数据无关。
- 红反馈探针：verify 加 class 后变红的是 placeholder color（uni-app H5 编译下 scoped `.input-error` 的 border-color 未落到 uni-input 外壳），非严格「边框变红」；本报告统一表述为「错误态红色视觉反馈缺失」，GREEN 轮须以真浏览器确认补规则后 login 确有可见红反馈。
- login 错误态未走真实失败登录流程触发（前端登录涉及后端），以「手动加 class」+ CSSOM 规则枚举双证据坐实，等价于 errMsg 为真时的渲染态。
- driver 守护进程在 PROBE_DONE / PROBE_ERROR_DONE 写入后仍不退出（agent-browser 已知卡死），已 `job_kill` 回收，日志与截图在 kill 前已完整落盘。
- OBS-1（mastery 横滚渐隐）仅观察，不立轮：权威无横滚提示条款、修复目标多解。

## 9. Hygiene

- HEAD `33830cbf…` 全程未变；`git diff --name-only` = 0；`git diff --check` = 0。
- auth 五路径 ABSENT（`.env` / `laiyipao/.env` / `laiyipao/deploy/.local.keys` / `laiyipao/deploy/remote-config.env` / `*.pem`+`*.key` 无命中）。
- 业务 vue / tokens / 契约 `git diff` = 0；全仓 `--r115-` = 0。
- 自启 job（静态 server ×3、driver ×3）全部 kill，`job_list` running/stopping = []。
- 产出全 UNTRACKED：`docs/laiyipao/recon/2026-11-29-010-round115-a-visual-recon.md` + `docs/laiyipao/audits/round115-a-visual/`（data 脚本+4 份日志 + screenshots 12 张），零真值入库。
