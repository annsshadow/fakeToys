# R27.messageCenter 断言收口

- 日期：2026-12-21
- 任务：t871（attempt 2，attempt_id `c72d6047-eaef-4fbf-a8fb-372123ae6b45`；attempt 1 `06609edd…` 被改派）
- 目标文件：`oa4rust/frontend/apps/desktop/src/views/R27.messageCenter.contract.test.ts`（135 行 / 36 断言 / 0 内存变异）
- 被测源码：`oa4rust/frontend/apps/desktop/src/views/MessageCenterView.vue`、`oa4rust/frontend/apps/desktop/src/main.ts`、`oa4rust/frontend/packages/apis/src/domainFacades.ts`

## 一、清单（改前）

| # | 行 | 类型 | 内容 |
| --- | --- | --- | --- |
| ① | 53–63 | 模板源码 | 两 section 的 role/aria-label 顺序、根 testid、无 im-section / to="/im" / 「去即时通讯」 |
| ② | 67–76 | 模板+脚本源码 | 概览含 unreadValue / '—' / noticeItems；noticeText 函数签名；字段按名正则；禁 `.split(` 与 `parts[n]` |
| ③ | 80–85 | main.ts 源码 | messages 路由 component、非 redirect、IMChat 删除、redirect 仅两处 |
| ④ | 89–106 | 源码 + 调用 | workbenchService 导入/调用/size 绑定/无 api 直连/无伪造 id；门面源码 4 条；真实调用 2 条端点断言 |
| ⑤ | 110–123 | 模板源码 | AsyncState loading/error/retry、EmptyState、v-for、v-else、reload invalidate、无造假成功 |
| ⑥ | 128–131 | 源码 | @click="reload"、today 路由、门面导出 |

`git ls-files` 确认存在；`git status --porcelain` 对该文件无输出。

## 二、判断表

| # | 判定 | 处理 |
| --- | --- | --- |
| ① | 真渲染结构 | 改为真挂载后查 DOM 的 region 顺序/label/testid 与裁撤项 |
| ② | 真渲染内容 | 真挂载 + 多行数据：id `a|b` 原样、subject 优先于 id、title 优先于 content；未读数缺失单独一条断言「—」 |
| ③ | 路由表写在 main.ts、未导出；导入 main.ts 会启动整个应用 | 保留源码断言并写理由；正则放宽为容忍空白；today 路由并入本条 |
| ④ 的调用部分 | 真调用 | 保留为挂载后的 calls 断言（精确端点、全部路径都在 inbox 前缀下） |
| ④ 的源码部分 | 接线/门面内部签名 | 删除：导入成功 + 真实端点调用已覆盖；size 选择器改为切换 select 后断言 `size/5` 请求 |
| ⑤ | 真渲染四态 | 真挂载 + pending/error/empty/data 四态；错误态点重试后重新请求 |
| ⑥ 的刷新 | 真交互 | 顶栏「重新加载」→ 两个查询各再请求一次 |
| ⑥ 的门面导出 | 导入成功即证明 | 删除 |

结果：7 个 it（6 条真行为 + 1 条带理由的 main.ts 源码断言），0 个内存变异。

## 三、测试结果

`npx vitest run src/views/R27.messageCenter.contract.test.ts` → 7 passed。

## 四、注入反证

| 注入 | 结果 |
| --- | --- |
| 概览 section 去掉 role="region" | 仅 ① 红 |
| noticeText title/content 顺序对调 | 仅 ② 红 |
| id 改成 `split('\|')[0]` | 仅 ② 红 |
| 未读数占位改成 `?? 0` | 仅 2b 红 |
| `listRecentMessages(size.value)` → 字面 20 | 仅 ④ 红 |
| 列表错误态去掉 `@retry` | 仅 ⑤ 红 |
| 顶栏按钮去掉 `@click` | 仅 ⑥ 红 |
| main.ts 路由 meta 标题改错 | 仅 ③ 红 |

两次文件的 SHA256 均在注入前后一致：
- `MessageCenterView.vue`：`839889F34D3F54DE72227DE02F8A19D311154DE731945634859A3549C35E9BC3`
- `main.ts`：`1FB64C83C32B49C17E81DD4F6599D488FE78ABADDD22344F65EDD6B318486A91`

## 五、格式无关证明

main.ts 写成 `path:    '/workbench/messages',` 与 `meta:   {    title: '消息与通知' }`（语义不变）：

- 旧 needle `path: '/workbench/messages',` 命中 = False；`meta: { title: '消息与通知' }` 命中 = False。
- 新正则测试：7 passed。
- 之后已还原（SHA 一致）。

## 六、门禁

- 定向 vitest：7 passed。
- typecheck：`apps/desktop` `npx tsc --noEmit` → exit 0。
- docs-integrity：exit 0（失效 0，tracked 7573）。

## 七、纪律

只改该族测试与本 note；未碰 `.local.keys`；未做任何 git 操作。
