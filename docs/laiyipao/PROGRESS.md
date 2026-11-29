# 来一炮 · 升级进度与续接指南

> 定位：本页是「优化循环」的**续接入口**——记每一轮做了什么、当前停在哪、下一步从哪继续。
> 与 `docs/ops/current-state.md`（全仓现量快照，2026-11-15 复核，已过时）分工不同：
> 本页只讲 laiyipao 升级循环的进度，不重复现量读数，也不改分册正文。

## 一、当前位置（续接先读这里）

| 项 | 当前值 |
|---|---|
| 工作分支 | `opt1000/laiyipao-ai-refactor` |
| 起点（merge-base） | `fe93c86e5` |
| 本分支 HEAD | `74022353a`（R124 部署后复查报告 + 3 截图） |
| 相对 origin/main | 领先 180 提交 / 落后 4 个 merge；两者 tree 与 merge-base 相同 |
| 总目标 | 完成 ≥1000 轮实质性美化与玩法升级（m00003） |
| 当前轮 | **R128：观察轮**（双侦察无四条件全中候选，不立轮、不预置 .gitignore） |
| 工作树 | 有大量历史未跟踪临时脚本（`.r*-*.sh` / `+after+` 文件），**均非入库对象**，勿 git add -A |

**续接三步**：① 读本页 §二的流程与 §五的硬约束；② 从 R129 起静态探查 + 双侦察；
③ 侦察四条件全中才立轮，否则记观察轮、HEAD 不动。

## 二、每一轮的标准流程（test-first RED → GREEN）

1. **静态探查**：队长在源码/契约中找候选，列已覆盖领域避免重复。
2. **双侦察**：A 路视觉/交互维度、B 路玩法/数据维度，各自用真 Chromium 三视口坐实；
   四条件（真实缺陷 / 正向权威口径 / 一致目标格式 / 真浏览器坐实）全中才立轮。
3. **裁定**：读两份报告、亲核源码与反向权威，写裁定；无候选则判观察轮收官。
4. **预置 .gitignore**：仅立轮时追加该轮 `data/` 规则（三行：recon / audit / postdeploy），
   `git check-ignore -v` 逐行命中才继续。
5. **规范 / RED**：写 SPEC、RED-evidence 与契约测试（真实 `fs.readFileSync` 读源码，
   唯一 class / 函数锚点，不依赖行号），独立复核 RED 必须 exit 1 且失败全为真缺口。
6. **实施 / GREEN**：最小 surgical 改动，契约 GREEN + 相关回归 + 全量 vitest + vue-tsc + build:h5 + diff-check 全绿。
7. **QA → 终审 → 五批发布 → 终态核验**：QA 三视口实拍并交报告；独立终审六维；
   release 按 B1 feat / B2 test / B3 docs / B4 audit / B5 postdeploy 五批精确 git add 提交；
   队长核 HEAD=REMOTE、bundle sha、截图 sha、令牌锚点、零真值后收官。

## 三、已发布轮次索引（R60–R124，共 36 轮全部发布）

四个分段各 45 提交（180 / 4），每段都从 postdeploy 闭环提交切分，段间可独立成 PR。

| 段 | 轮次范围 | 段末提交 | 提交数 |
|---|---|---|---|
| 段1 | R60–R81 | 6a18e7e9b | 45 |
| 段2 | R88–R100 | 187aeb0ee | 45 |
| 段3 | R101–R110 | d23ea384c | 45 |
| 段4 | R111–R124 | 74022353a | 45 |

| 轮次 | 主题（feat 摘要） | 闭环提交 | 段 |
|---|---|---|---|
| R60 | 全站48处role=button补齐键盘可达(tabindex+keydown.enter)与cursor | eead131e6 | 段1 |
| R61 | v-aria-native 指令桥接原生 input 的 aria-label | 932106f19 | 段1 |
| R64 | feat(r64) 战报详情辅助面板竞态守卫：await 恢复后复核序号，丢弃过期响应 | 57b73a05f | 段1 |
| R66 | feat(r66) 宝石图鉴缓存 JSON 解析纳入 try/catch，损坏缓存走诚实空态 | 501fa8733 | 段1 |
| R69 | feat(r69) 昵称提交在途反馈与防连点：busy/guard/finally/按钮文案/disabled | a0e1ead08 | 段1 |
| R71 | R71 验真页记录时间本地化（y-mm-dd hh:mi） | ea82592a6 | 段1 |
| R72 | R72 搜索空态极端值溢出修复（.search-empty-text） | def111dd8 | 段1 |
| R73 | R73 战场图例弹层焦点管理与键盘闭环 | 74a895223 | 段1 |
| R81 | R81 skills图鉴收集进度条一致性美化 | 6a18e7e9b | 段1 |
| R88 | R88 battles 战绩趋势图图例修正（图例一行四语义覆盖） | 43a252d90 | 段2 |
| R93 | R93 RecomputesView 骨架屏一致性 | b4bedf839 | 段2 |
| R94 | R94 DefensesView 空态 CTA 与 reason 一一对应 | 639e77647 | 段2 |
| R95 | R95 我的页返回按钮键盘可达 (t225) | 85d5b0d91 | 段2 |
| R96 | R96 六页空态CTA键盘可达补漏 | 586f77c22 | 段2 |
| R97 | R97 两处复制失败反馈补漏 (t236) | 358901feb | 段2 |
| R98 | R98 三页表单Enter提交键盘入口 (t243) | 05f2acf30 | 段2 |
| R99 | R99 19处link补键盘可达三属性(t250) | 9df4eee0d | 段2 |
| R100 | R100 四处页面九处交互行补键盘三属性 | 187aeb0ee | 段2 |
| R101 | 四处语义可访问性属性补全与r61守卫增补 | 5ec099e55 | 段3 |
| R102 | 首页五处CTA补键盘可达三件套 | 91e776228 | 段3 |
| R103 | R103 时间线抽屉键盘闭环八处改点 | b4e0194ca | 段3 |
| R104 | 骨架屏加载态 a11y 契约 13it | 0151ce97e | 段3 |
| R105 | R105 顶栏 768 横溢修复三处 CSS 改点 | 7911e9a01 | 段3 |
| R106 | 首页四类次级可点击控件补min-height:88rpx触摸目标 | 528e6477d | 段3 |
| R107 | 表单校验错误a11y语义(桥接aria-invalid/describedby+错误节点id) | 652e237fb | 段3 |
| R109 | 10处AI优先级CTA补键盘三件套(role/tabindex/keydown.enter) | f11a1eae3 | 段3 |
| R110 | 搜索空态清除键盘可达(6页clear-search补role/tabindex/enter) | d23ea384c | 段3 |
| R111 | tokens.css 补 --accent-ink: #ff8659 令牌定义 | 5bc72e4c0 | 段4 |
| R112 | R7对比弹层dialog语义+ESC+Tab陷阱+焦点移入归还(两页) | f4aef2dc2 | 段4 |
| R113 | 场均时长单位跨端口径一致(ms→s, /1000) | 33830cbf2 | 段4 |
| R115 | 登录表单校验失败输入框红框语义 | 112852e91 | 段4 |
| R118 | R14对比弹层dialog键盘闭环(battles/reactions) | 5c0475b3d | 段4 |
| R120 | 筛选/切换chip键盘四件套可达性(10页16组) | d1810c62e | 段4 |
| R121 | R121 七页结果数补 aria-live=polite + role=status 实时播报语义 | 8c7b4a308 | 段4 |
| R122 | R122 五页筛选/切换 chip 补键盘四件套 | c52d5f3e7 | 段4 |
| R124 | R124 专精树节点三态文字标签 | 74022353a | 段4 |

## 四、观察轮（侦察后不立轮，HEAD 不动）

| 轮次 | 不立轮原因 |
|---|---|
| R108 | 进度语义堆砌 + marginalGain 有反向权威 |
| R114 | 时间/日期 7 函数有契约锁定；胜率精度各端自洽无正向权威 |
| R116 | reduced-motion 全局兜底 + 对比度/焦点/正负色均有权威与真浏览器证伪 |
| R117 | rank undefined 分为合成夹具产物；NaN% 有双守卫；maxlength 合理 |
| R119 | 视觉层级零横溢；uni-app H5 编译补齐输入属性属伪缺陷；同值令牌化改点不唯一 |
| R128 | AI 推荐/因果链/收益预估/克制诊断六方向全落地且有契约锁（B 路 SKIP 非 PASS） |

观察轮侦察报告按惯例**不入库**（历史 R114/R116/R117 均未入库；仅聚焦侦察如 R118 入库）。

## 五、硬约束（续接必守）

- **中文**回答；**零真值**入库（密钥/token/口令/真实域名/IP/个人路径一律不写）。
- **精确 git add 逐文件**，禁 `-A` / `.`；release 唯一提交；push 走本地代理端口（按环境配置），不通改直连 + HTTP/1.1 并如实披露。
- 契约正则：`String.fromCharCode(92)` 单次拼接（勿双写 BS，否则匹配字面 \s）；
  箭头函数参数须显式类型标注（否则 vue-tsc TS7006）；取模板范围用 `lastIndexOf('</template>')`
  （部分页有多个 `<template v-if>` 分支）。
- `role=button` 等 UNI-TEXT 的 H5 `focus()` 不生效，焦点常落 BODY——按 R103 先例如实披露，
  契约静态守源码，**不冒充 PASS**。
- 后端 8080 未起时，浏览器证据全为 init-script 网络层合成（零真值），须标注合成；
  动态属性读取注意 Vue 异步时序，同步读到的 `true` 常是假象，须延迟复核。
- 本页所在 `docs/laiyipao/` 在 mkdocs 白名单内可发布；新增 `docs/` 顶层 md 才需同步 `exclude_docs`。
- `docs/ops/current-state.md` 的净零行、A346/A349/A357 名册、根 README 的守卫数字
  均**不可**顺手改；本页不触碰这些约束。

## 六、下一步（R129 起）

1. 重新做静态探查，避开 §三已发布轮次与 §四已证伪方向。
2. 两条侦察线并行：视觉/交互维度、玩法/数据维度；任务书须附全局授权与已覆盖清单。
3. 侦察四条件全中才立轮；若上游 429/502 限流，队长静态接手核实，不空等。
4. 立轮后按 §二七步走完，最后更新本页 §一当前位置与 §三索引。

---

[![](https://img.shields.io/badge/powered_by-dsh-4D6BFE?style=flat-square&logo=deepseek&logoColor=white)](https://github.com/deepseek-ai/deepseek-harness)
