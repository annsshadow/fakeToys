# miniapp 首屏冷启动体积分析：无确定性可优化项（不改代码）

- 任务：t597（attempt `2941200e-5e0c-4376-8f3a-f1341f61e089`）
- 结论：首屏 JS 全部是框架运行时，业务代码已按页面拆包；没有可在“不改用户可见行为”前提下确定削减的应用级体积。未改任何源码。

## 1) H5 产物与首屏实际加载集合

`build:h5` 产物总计 1,044,933 字节。`index.html` 首屏固定加载：

| 资源 | 字节 |
| --- | ---: |
| `assets/index-BFwDWnxO.js`（入口） | 248,890 |
| `assets/index-BeYk7l3z.css`（全局样式） | 49,040 |
| `assets/uni.042e3945.css`（框架样式） | 12,961 |

启动页 `pages/index/index` 再由路由动态加载 `pages-index-index.DhzhBhqS.js` 22,251 字节与 `index-BQYgHA5a.css` 11,462 字节。首屏合计约 344,604 字节。

其余页面已是独立 chunk（battle 100,222、me 45,399、battles 36,304、stage 27,737……），CSS 也按页面拆分（battle 24,396、stage 13,398、me 4,533……）。页面级懒加载已经由构建器完成，没有可再拆的主包页面代码。

## 2) 入口 chunk 的模块归属（证据）

临时在 `vite.config.ts` 打开 `build.sourcemap` 重新构建，解析 `index-BFwDWnxO.js.map`（11 个模块，sourcesContent 合计 1,507,436 字符），按源码字符数排序：

| 模块 | 字符 |
| --- | ---: |
| `@dcloudio/uni-h5/dist/uni-h5.es.js` | 808,408 |
| `@dcloudio/uni-h5-vue/.../vue.runtime.esm.js` | 341,967 |
| `vue-router/dist/vue-router.mjs` | 151,658 |
| `@dcloudio/uni-shared/dist/uni-shared.es.js` | 83,312 |
| `pinia/dist/pinia.mjs` | 76,932 |
| `@vue/shared/dist/shared.esm-bundler.js` | 20,762 |
| `@dcloudio/uni-i18n/dist/uni-i18n.es.js` | 14,269 |
| `@dcloudio/uni-app/dist/uni-app.es.js` | 7,875 |
| `src/directives/ariaNative.ts` | 1,270 |
| `src/App.vue` | 602 |
| `src/main.ts` | 381 |

即入口 chunk 里没有任何页面或组件代码，全是 uni-h5 / Vue / vue-router / pinia 运行时，加应用入口三件套。这些是首屏必需，不能懒加载或删除。

分析用的临时 sourcemap 配置已还原：`vite.config.ts` SHA256 前后均为 `89D077974805E11B3D8103B7C937F35A4D293AD2227B76805E4B4600299DD257`，并重新构建去掉了 `.map`（dist 总计仍为 1,044,933）。

## 3) 重依赖逐项核查

- 图标库：没有第三方图标库。`components/Icon.vue`（6,984）与 `components/DefIcon.vue`（6,049）是零依赖手写 SVG。
- 「仅在分包页使用、可移出主包」的组件：不存在。`DefIcon` 被主包 bag/battle/equipment/reactions 与分包 enemies/gems/skills/skins 同时使用；`Icon` 被 battle/index/login/stage/shop 使用（easycom 自动注册，只看 import 会漏，已按模板使用统计）。
- 图表/工具库：`package.json` 运行时依赖只有 vue、pinia、@dcloudio/uni-*；没有可拆的整包库。
- 静态音效 `static/sfx/*.wav`（约 40KB）不进入首屏 JS，按需播放时加载。
- `index.vue` 的静态 import（store/game、api/client、utils/share、game/elements、Icon、statusBar）都在 setup 路径上直接被首屏使用，动态化会改变首屏行为。

## 4) 注入反证

本单没有改任何源码，因此没有可注入的改动；上面用「临时打开 sourcemap 再还原并比对 SHA」证明了分析过程本身不留下改动。

## 5) 未做的可选项（属于产品取舍，不在本单）

`preloadRule` 目前是 `index → subPackages/extra`，冷启动会把整个分包（241,166 字节源码口径）一起下载。取消预载能减小首启下载，但首次进入任一分包页会多一次等待，属于用户可见行为变化；t594 已评估过分包拆分，本单不动策略。

## 门禁

| 命令 | 结果 |
| --- | --- |
| `npm run type-check` | 0 |
| `npm run type-check:test` | 0 |
| `npm test` | 0（2721 passed \| 2 skipped） |
| `npm run build:h5` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0（58 份 solutions，失效 0） |

## 未做

- 未改源码（无确定性收益）。
- 未 git add/commit/push。
