# laiyipao miniapp 美术资源盘点与升级路线（t444，只读）

- 日期：2026-12-19
- 性质：**只读盘点 + 方案**。没有改任何产品代码、资源或测试；唯一产物是本文件。
- 范围：`laiyipao/miniapp`（uni-app，含 `src/` 与已构建的 `dist/build/h5`）。
- 与 t443 的边界：t443 改战斗表现；本单不碰任何文件，实施建议留给后续实施单。

## 0. 一屏结论

**这套游戏的「美术资源」不是贴图，而是程序化 canvas + 内联 SVG + CSS 令牌。**

- 静态资源总共只有 **8 个 WAV 音效，67 032 字节（0.06 MiB）**；**图片资源为 0**。
- 战场画面由 `render/canvas.ts`（108 KB 源码）用 Canvas 2D 逐帧绘制，入口 `BattleRenderer`（`:359`），
  页面在 `pages/battle/battle.vue:1510` 实例化。
- 图标是手写内联 SVG（`components/DefIcon.vue`、`components/Icon.vue`），不是图标图片。
- 因此「升级美术资源」的正确落点是**绘制管线/视觉参数**（路线 A），而不是换贴图；
  引入图集（路线 B）需要美术源文件并且要新增加载/打包/降级三件事。

## 1. 静态资源盘点

| 面 | 文件数 | 总量 | 明细 |
|---|---|---|---|
| `src/**` 图片/音频/字体 | **8** | **67 032 B（0.06 MiB）** | 全部是 `.wav` |
| `dist/build/h5/**` 同口径 | **8** | **67 032 B** | 与 `src` 逐字节相同（`static/` 原样拷进产物） |

Top 8（全部资源，按字节）：

| 文件 | 字节 |
|---|---|
| `src/static/sfx/lose.wav` | 22 094 |
| `src/static/sfx/win.wav` | 18 566 |
| `src/static/sfx/leak.wav` | 10 628 |
| `src/static/sfx/reaction.wav` | 6 660 |
| `src/static/sfx/kill.wav` | 3 792 |
| `src/static/sfx/shot.wav` | 2 470 |
| `src/static/sfx/hit.wav` | 1 808 |
| `src/static/sfx/tap.wav` | 1 014 |

**主包 / 分包**：`src/pages.json` 共 147 行，只有 `easycom` / `pages`（23 页）/ `globalStyle`；
**没有 `subPackages`、没有 `preloadRule`、没有 `tabBar`、没有 `condition`**（逐段读全文确认，尾部止于 `globalStyle`）。
⇒ 目前所有页面与 8 个音效都在**主包**里；已构建的产物只有 `dist/build/h5`（H5 单包）。

## 2. 加载方式

| 项 | 现状 | 证据 |
|---|---|---|
| 音效路径 | 本地静态路径，拼 `BASE_URL`：`assetPrefix() + "static/sfx/" + name + ".wav"` | `src/audio/sfx.ts:189-190`；`assetPrefix` `:91-94`（`assetPrefixFor` `:83-89`，H5 子路径部署靠 `BASE_URL`） |
| 音效实例 | **懒创建**：首次播放才 `uni.createInnerAudioContext()`，按名字复用；**不预加载**（微信并发 context 有上限） | `src/audio/sfx.ts:112-113`（注释）、`:189`；播放 `:205` |
| `import.meta.glob` / `?url` / `require(图片)` | **零命中** | 全 `src/**/*.ts|vue` 搜索无结果 |
| 远程 CDN 素材 | **零命中**（没有任何图片/音频 URL） | 同上 |
| 页面/组件级图片引用 | **零**（`<image>` 也没有资源文件可指） | 资源盘点为 0 图片 |

## 3. 渲染形态判定：程序化，不是贴图

| 视觉面 | 形态 | 绘制入口（file:line） |
|---|---|---|
| 战场总绘制 | Canvas 2D，`requestAnimationFrame` 驱动 | `render/canvas.ts:359` `class BattleRenderer`；`pages/battle/battle.vue:1510` `new BattleRenderer(canvas, eng)` |
| 画布获取 | H5 的 `uni-canvas` 无 `getContext`，必须 `uni.createSelectorQuery().fields({node:true})` | `pages/battle/battle.vue:1243-1260` |
| 背景 / 视差 | 离屏图层 + `drawImage(layer)`（画出来的，不是图片） | `render/canvas.ts:808` `drawBackground`、`:902` `drawFarParallax`、`:909` `drawImage` |
| 地形 / 基地 / 敌人 / 弹道 | 逐帧程序化绘制 | `:777` `drawTerrain`、`:778` `drawBase`、`:789` `drawEnemy`、`:786` `drawProjectile` |
| 特效 / 粒子 / 飘字 | 程序化粒子与径向精灵 | `:693` `drawEffects`、`:227` `makeBurstParts`、`:244` `makeShardParts`、`:259` `makeArcPts`、`:203` `makeRadialSprite` |
| HUD / 面板 / 波次 / Buff | 程序化 | `:797` `drawHud`、`:792` `drawWaveBanner`、`:795` `drawWavePanel`、`:796` `drawBuffPanel`、`:794` `drawPopups` |
| 敌人外观参数 | 程序化（按 defId/category/boss 分支） | `render/canvas.ts:80` `enemyVisual` |
| 界面/内容图标 | 手写内联 SVG（渲染函数产出原生 svg 节点） | `components/DefIcon.vue`（`DEFS` 表）、`components/Icon.vue` |
| 配色 / 排版 | CSS 令牌 | `styles/tokens.css`、`styles/common.css` |

要点：`drawImage` 的两处只画**离屏 canvas 图层**，不存在从图片文件解码的路径。所以「换贴图」不是改几张图，
而是要在渲染管线里新增图片加载、降级、缓存与打包。

## 4. 交叉引用 / 未用清单

| 判定 | 结果 |
|---|---|
| 未被引用的资源 | **0 个**：`SFX_NAMES`（`audio/sfx.ts:33`）恰好是 8 个名字，与 8 个 wav 一一对应；播放点覆盖全部名字（`battle-sfx.ts:44,50,55,58,61,64,67` + `battle.vue:1881` 的 `tap`） |
| 重复图 | 无（没有图片） |
| 超大图 | 无（没有图片；最大资源是 22 KB 的 lose.wav） |
| 未压缩资源 | 8 个 wav 是未压缩 PCM（可选项：转 mp3/aac，见 §7） |

## 5. 三条升级路线对比

### A. 程序化视觉增强（推荐，零素材依赖）

- **改动面**：`render/canvas.ts` 的既有 `draw*` 与视觉参数；`styles/tokens.css` 的配色；可选配置开关。
- **工作量**：S/M（第一批小切片 0.5–1 天；完整视觉重做 3–5 天）。
- **包体 / 性能**：包体基本不变（只涨代码，几 KB～几十 KB）；性能是主要成本（每帧多画几层），
  现有 `render/perf_frame.test.ts` 与 `game/perf_baseline.test.ts` 是回归尺子。
- **验证方式**：`render/canvas.test.ts`、`render/perf_frame.test.ts` 全绿 + 帧预算断言；视觉契约测试
  （`styles/visual_*.contract.test.ts`）；可选人工截图对比。
- **风险**：低-中。低端机掉帧、颜色对比度回归（已有 a11y 契约测试兜底）。
- **适合**：没有美术源文件，但想立刻提升观感。

### B. 引入图集素材（需要美术输入）

- **改动面**：`render/canvas.ts` 新增图片加载/降级；`static/` 资源；打包配置（分包/CDN）；资源清单守卫。
- **工作量**：M/L（管线 2–3 天 + 素材制作另行）。
- **包体 / 性能**：包体明显增大（图集）；必须配合分包或 CDN，否则撞微信主包限制；
  运行时多图片解码与内存，低端机更吃紧。
- **验证方式**：资源清单（每张图有引用）、加载失败降级到程序化、`drawImage` 路径的渲染测试、真机包体检查。
- **风险**：中-高。需要美术源文件、图集切图规范、H5/小程序两端的路径与解码差异；失败时要能降级。
- **适合**：有稳定美术产出、且愿意维护图集管线之后。

### C. 压缩 / 按需加载 / 清理未用（立即可做）

- **改动面**：`audio/sfx.ts` 的格式（wav → mp3/aac）、`pages.json` 的分包与 `preloadRule`、
  一条资源清单守卫测试。
- **工作量**：S/M（音频转码 S；分包 S；守卫 S）。
- **包体 / 性能**：音频总量 67 KB，压缩收益很小（可能只省几十 KB）；**真正有结构价值的是分包**
  （23 页全在主包 → 首开只载首屏所需）。
- **验证方式**：构建产物清单（主包/分包体积）、`pages.json` 结构断言、真机播放/进入分包页。
- **风险**：低（音频格式要两端兼容；分包要确认入口页不被拆出去）。
- **适合**：现在就能做，且不依赖美术。

## 6. 本轮可立即实施的 3 项（无需美术素材）

1. **分包 + 预载**：把非首屏页（商城/排行/皮肤/公告/邮件/图鉴等）拆进 `subPackages` 并配 `preloadRule`，
   主包只留首页/战斗/登录等热路径。改动 `miniapp/src/pages.json`（+可能的资源归位）。
2. **程序化视觉增强第一批**：在 `render/canvas.ts` 既有 `draw*` 里加可开关的层次（渐变背景、敌人描边、
   命中粒子），用 `styles/tokens.css` 的令牌取色，不新增任何素材；以帧预算测试为判据。
3. **资源清单守卫**：一条测试断言 `static/**` 下每个资源都被 `SFX_NAMES`（或引用表）点过、且清单里的名字都有文件
   —— 防未来新增未用资源（本单已确认当前 8/8 全用）。

可选第 4 项：把 8 个 wav 转 mp3/aac（收益小，真机兼容性需验）。

## 7. 确定性浪费清单（只列，不修）

| 项 | 现量 | 是否浪费 |
|---|---|---|
| 未使用图片/音频 | 0 | 无浪费 |
| 重复打包的资源 | 0 | 无浪费 |
| 超大图 | 0 | 无浪费 |
| 未压缩 PCM 音频 | 8 个 wav / 67 KB | 可选优化，收益小（< 0.1 MiB） |
| **全量页面在主包** | 23 页 / 无 subPackages | **结构性浪费**（首开体积），最值得做的一项 |

## 8. 需要美术输入才能做的项

- 图集/贴图替换（角色、敌人、地形、UI 皮肤）——需要美术源文件与切图规范。
- 背景音乐与音效重制——需要音频素材。
- 高质量图标集——现有手写 SVG 可保留，替换需要设计稿。

## 9. 门禁与边界

- `node scripts/check-docs-integrity.mjs` → EXIT=0（结果见任务回执）。
- 只读：未改任何产品代码、资源或测试；未碰 `.local.keys`；未 git add/commit/push。
