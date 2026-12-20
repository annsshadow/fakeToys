# 源码文本断言族第九批：R14 workbenchTodo + C9 designSystemConvergence

- 日期：2026-12-20
- 任务：t674（同 t663/t666/t668/t669 判据，见 note 083/084/085/086）
- 范围：`oa4rust/frontend/apps/desktop/src/views/R14.workbenchTodo.contract.test.ts`、
  `oa4rust/frontend/apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts`
- 新增：`oa4rust/frontend/apps/desktop/src/views/WorkbenchTodo.filterSortDetail.contract.test.ts`

## 1. 判据（沿用 note 083）

一条源码文本断言可行为化，当且仅当：被保护的是**前端可观测行为**，且能用「挂载组件 + 交互 + 断言 DOM」
替代；只删被替代的条目，同族其它条目不动；无法行为化的（断言配置文件/文件存在/fixture 自证/风格守卫/
自检）如实写理由并跳过；冗余（被其它行为断言覆盖）删除并注明。

## 2. R14 workbenchTodo 逐条判断（原 8 条）

| 条目 | 断言对象 | 能否行为化 | 处置 |
|---|---|---|---|
| 1 视图存在+四字段+来源类型+筛选/排序区块一页一职责 | 文件存在 + 模板源码 | 部分：四字段/来源/区块结构已由 R47/R616/labels 行为测试覆盖；文件存在断言无法行为化 | 保留（负向风格守卫：无 checkbox、无 approveTask/rejectTask 仍只能源码断言） |
| 2 门面 getMyTodos + role=alert + 无造假占位 | 源码文本 + 门面文件 | 否：门面文件级断言前端挂载触达不到 | 保留 |
| 3 筛选真消费 keyword→appliedKeyword | 源码正则（matchKw 用 appliedKeyword、onSearch 写 appliedKeyword） | **是**：可挂载 + 输入 + 提交 + 断言 DOM | **删除源码断言 → 行为测试①** |
| 4 排序真消费 sortBy→sortedTodos | 源码正则（.sort(、sortBy.value） | **是**：可挂载 + 切下拉 + 断言行序 | **删除源码断言 → 行为测试②** |
| 5 点开真消费 detailPath | 源码正则（'/approval/detail/' + row.id） | **是**：可挂载 + 断言行内 href | **删除源码断言 → 行为测试③** |
| 6 字段按名取值不按位置拆分 | 源码文本（row.title/source/dueTime/status + 禁 split/parts） | 否：字段真值进 DOM 已由 R47 行为覆盖；此处是"禁位置拆分"风格守卫 | 保留（风格守卫） |
| 7 门面命中 fixture 路由 + Object.assign 五键 | 活调用（行为）+ 门面文件源码 | 活调用已是行为断言；门面文件断言无法行为化 | 保留 |
| 8 路由权威 component + 裁撤页删除 + login 兜底 | main.ts 源码 + 文件存在 | 否：路由表与文件存在断言，配套路由集成测试（另一条线） | 保留 |

结果：R14 从 8 tests → 5 tests；新增行为测试 3 tests；两族合计仍 17 tests。

## 3. 转换：WorkbenchTodo.filterSortDetail.contract.test.ts

jsdom + `vi.mock('@oa4rust/sdk')` + `vi.mock('@tanstack/vue-query')` + `createApp` 真挂载
`WorkbenchTodo.vue`；`router-link` 用轻量 stub 渲染成 `<a :href>`。三条行为用例：

1. 输入关键字但未 submit → 列表仍三行（证明 keyword 未直接参与过滤）；submit → 只剩匹配行（证明 appliedKeyword 参与）；
2. 默认按 createTime 排序（Zebra/Middle/Alpha），切换 sortBy=title → 行序翻转为 Alpha/Middle/Zebra（证明 sortedTodos 真消费）；
3. 每行 `.o2-row-title` 的 href 指向 `/approval/detail/{id}` 且按行 id 分别生成（证明 detailPath 按名读取）。

数据刻意让标题序与创建时间序相反，使"排序是否真生效"可判定；两行不同 id 使"是否按行 id 生成"可判定。

## 4. 注入反证（改坏行为，不是格式）

把 `WorkbenchTodo.vue:82` 的 `const matchKw = appliedKeyword.value.trim().toLowerCase()` 改成
`const matchKw = keyword.value.trim().toLowerCase()`（输入即过滤，绕过 submit）：

```
AssertionError: 未 submit 时 keyword 未写入 appliedKeyword，列表不应被过滤:
  expected [ 'Zebra 审批', 'Middle 抄送', 'Alpha 待阅' ] to deeply equal [ 'Alpha 待阅' ]
 Test Files  1 failed (1)   Tests  1 failed | 2 passed (3)
```

还原后 `restored_sha256=01435C30FED26FB6019F61DECDBDCB5A7414436F2B806EC9963CBCD71913B504 matches_original=True`。

## 5. 格式无关证明（只改空白）

把 `appliedKeyword.value.trim()` 写成 `appliedKeyword .value.trim()`（JS 等价，行为不变）：

```
OLD_NEEDLE_MATCHES=False     ← 被删掉的旧正则 /const matchKw = [^\n]*appliedKeyword\.value/ 必红
 Test Files  1 passed (1)    ← 新行为族仍绿
      Tests  3 passed (3)
```

文件按备份字节还原（SHA 同 §4）。即：同一处纯格式改动让旧断言红、新断言绿。

## 6. C9 designSystemConvergence 逐条判断（原 9 条，全部保留）

| 条目 | 断言对象 | 能否行为化 | 保留理由 |
|---|---|---|---|
| ①1 @import/@theme/:root 令牌定义 | `o2-design.css` 源码 | 否 | CSS 令牌编译配置断言；"令牌存在"无组件挂载点，需真编译 CSS + 计算样式比对（另一条线） |
| ①2 三层声明 + styles 目录仅一份 | CSS 注释 + 目录清单 | 否 | 文件存在/目录结构断言，非行为 |
| ①3 o2-* 引用 ≥555 处 | 全 `.vue` 源码计数 | 否 | 风格/规模守卫（路线图基线），源码计数即其契约本身 |
| ①4 Tailwind Vite 插件保留 | `vite.config.ts` + `package.json` | 否 | 构建配置断言；能否编译需真跑构建（build:check 门禁另测） |
| ②1 main.ts 不 import naive-ui / NConfigProvider | 入口源码 | 否 | 构建/入口配置断言 |
| ②2 直接渲染 RouterView + 挂载点 | 入口源码 | 否 | 同上；入口是应用启动点，不做组件级挂载 |
| ②3 vite 移除 UnoCSS 空转插件 | `vite.config.ts` | 否 | 构建配置断言 |
| ②4 vite 不保留 naive 分包 | `vite.config.ts` | 否 | 构建配置断言 |
| 反证：塞回 NConfigProvider 断言必失守 | 对源码字符串做内存变异 | 否 | 自检（断言"断言本身"不为同义反复），与 R143 第 4 条同型 |

C9 九条的契约对象全是构建配置、CSS 源文件、目录结构与计数基线，没有任何一条对应"组件挂载后可观测行为"；
按判据 §1 全部保留，不做形式化转换。C9 测试文件零改动。

## 7. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm exec vitest run apps/desktop/src/views/R14.workbenchTodo apps/desktop/src/views/WorkbenchTodo.filterSortDetail apps/desktop/src/contracts/C9.designSystemConvergence` | 0（3 files / 17 tests） |
| `cd oa4rust && pnpm typecheck` | 0 |
| `cd oa4rust && pnpm test`（全量） | 0（见下） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 8. 限制

- R14 保留的 5 条中，条目 1/2/6/8 仍含源码/文件断言（风格守卫、文件存在、门面文件、路由表），前端行为断言替代不了。
- C9 九条全部保留，仍受 biome 格式化影响；但其契约对象（构建配置/CSS/计数）无行为等价物，属判据允许的保留类。
