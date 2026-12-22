# miniapp 第二分包评估：extra 按功能域拆分（结论：不拆）

- 任务：t594（attempt `244666ce-5832-42a9-87a7-eb286197e1cc`）
- 现状：`subPackages/extra` 一个分包，`pages.json` 注册 13 页（任务描述写 16 页，应为旧数；以 pages.json 为准），`preloadRule` 只有 `index → subPackages/extra`

## 1) extra 按功能域聚类

体积口径：页面目录内非测试源码字节（`.vue`/`.ts`，排除 `*.test.ts`），与 071 note 一致。

| 功能域 | 页面 | 体积（字节） |
| --- | --- | ---: |
| 图鉴/学习 | gems 19,988、enemies 18,684、skills 41,651、skins 17,227 | 97,550 |
| 商店/成长 | shop 23,326、signin 28,487、mastery 22,618 | 74,431 |
| 社交/邮件/排行 | mail 3,151、announcements 11,463、rank 19,377、share 5,317 | 39,308 |
| 战斗相关 | verify 28,478、endgame 1,399 | 29,877 |
| 合计 | 13 页 | 241,166 |

共享依赖（extra 页面 import 的主包组件）：

- `components/DefIcon.vue`：enemies、gems、skills、skins 四个页面引用（全部落在“图鉴/学习”域内）。
- `components/Icon.vue`：shop 一个页面引用。

`@/pages/_shared/*` 等主包模块本来就随主包下载，分包引用主包代码是允许方向，不构成拆包障碍。

## 2) 关键成本

- 跨包跳转：同包 `navigateTo` 走已下载代码；跨分包且目标未下载时要先下载，必须带 `fail` toast。
- extra 内部现有跨域跳转（源码扫描）：`endgame → mail`、`endgame → signin`、`gems → shop`（另有 gems/skills 自跳）。
- 共享组件：`DefIcon.vue` 若按域拆分且被两包引用，只能留在主包（体积回到主包）或复制（双份维护）；本次聚类里它恰好只在图鉴域内，但 `Icon.vue` 等其它共享件随时会跨域。
- 入口分布（主包源码里的 `/subPackages/extra/pages/*` 命中）：`index.vue` 9 处（菜单 8 + 公告）、`reactions.vue` 2、`me`/`battle`/`battles`/`bag`/`r12GrowthPriority` 各 1。除 mail（只从 endgame 进）与 share（外部分享落地）外，各域都有 index 直达入口。

## 3) 决策门槛与结论

门槛：只有「某域冷门且体积明显」才值得独立分包。

- 最大的图鉴域 97,550 字节，但 gems/enemies/skills/skins 全在 index 菜单，不冷门。
- 最小的社交域 39,308 字节，其中 rank、announcements 也从 index 进；真正冷的只有 mail（3,151）与 share（5,317），单独成包收益 < 10KB。
- 若 index 同时预载两个分包，则没有任何下载收益；若只预载一个，另一包会在 `endgame → mail`、`gems → shop` 这类现有跳转上变成跨包下载，体验变差。
- 还需付出：新 root、pages.json/测试路径同步、守卫扩展与注入反证的维护成本。

结论：收益不足，**保持单分包现状**。若未来 extra 增长到数百 KB，或某域出现明确冷门入口，再按“冷门 + 体积明显”重评。

## 门禁

| 命令 | 结果 |
| --- | --- |
| `npm run type-check` | 0 |
| `npm run type-check:test` | 0 |
| `npm test` | 0（2721 passed \| 2 skipped） |
| `npm run build:h5` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0（58 份 solutions，失效 0） |

## 未做

- 未新增第二分包（收益不足）。
- 未 git add/commit/push。
