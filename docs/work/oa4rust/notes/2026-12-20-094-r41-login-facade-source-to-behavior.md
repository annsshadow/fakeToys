# t675 — R41 accountManagement + loginVisualFacade：源码文本断言转行为断言

- 日期：2026-12-20
- 任务：t675（attempt 2 `ff949880-9c50-4a78-a8a8-6e78c5a51102`；attempt 1 被改派）
- 判据来源：`2026-12-20-085-source-text-assertion-resilience.md`（能行为化 → 行为断言 + 改坏注入；不能 → 保留写理由；冗余 → 删除注明）
- 范围：只改这两个测试文件，产品代码零改动
  - `oa4rust/frontend/apps/desktop/src/views/R41.accountManagement.contract.test.ts`
  - `oa4rust/frontend/apps/desktop/src/utils/loginVisualFacade.contract.test.ts`

## 1. R41（改后 8 条）

| 原断言 | 判定 | 现断言 / 理由 |
| --- | --- | --- |
| ① `main.ts` 的 `/org/accounts` 路由块、redirect 清单、裁撤页残留 | **保留** | `main.ts` 是应用引导，没有导出路由表；行为化就得执行整个 `createApp` 引导，超出视图契约。断言的正是「路由注册文本」这个唯一可检查载体。 |
| ② 三个 `role=region` 的源码锚点 + 顶层 opening 行严格相邻 | **行为化** | 挂载后取 `[role="region"]`：数量 3、aria-label 顺序「账号概览→账号列表→返回通讯录」、同一父级顶层兄弟、各区块内容归位。 |
| ③ `AsyncState/EmptyState/ul` opening 行严格相邻 | **行为化** | 手动拨动 query 返回：loading（`role=status`「加载中」）→ error（服务端原文 + 点「重试」触发 `refetch` 1 次）→ empty（「暂无账号数据」）→ normal（`am-list` 两行）。 |
| ④ `row.name/mobile/email/locked` 出现在列表源码 | **删除（冗余）** | ⑦ 已在真实渲染的 DOM 里断言这些字段值。 |
| ④ `orgPersonService.listLoginAccounts()` 与端点正则 | **删除（冗余）** | ⑦ 断言真实调用路径就是 `GET /person/list/-/next/100`。 |
| ④ `searchPeople({})` 不存在 | **删除（冗余）** | ⑦ 断言没有任何 POST（旧 bug 正是空 body POST）。 |
| ④ `.split(/.parts[/[0]/[1]`、`api.get(`、`api.post(` | **保留** | 风格/架构守卫：字段齐全时位置拆分也渲染正确、等价直连行为上无法区分，行为断言区分不了。 |
| ④ 门面其它方法存在 + 顶层 `Object.assign(apis,` 计数 | **保留** | 不在本视图行为面内，是门面自身契约。 |
| ⑤ `:key="accountKey(row)"` + `accountKey` 取值优先级 | **保留** | `v-for` 的 `:key` 是渲染器内部状态，DOM 不可观测；取值优先级是纯实现细节。 |
| ⑥ 源码含 `—`/`数据源`/`role=alert`/`NoticeBar`/`EmptyState`/`@click`/`to=`/`href="#"` | **行为化（+ ⑥b 新增）** | 挂载后：`data-testid` 存在、文本含「数据源」、`a[href="/org/directory"]` 文案为「返回通讯录」、无 `a[href="#"]`、存在 `role=alert` 与 `role=note`、「重新加载」真按钮。⑥b：缺字段行显示「手机—/邮箱—/部门—」。 |
| ⑦ 运行时真渲染 | 不动 | 原本就是行为断言。 |

## 2. loginVisualFacade（8 条）

| 原断言 | 判定 | 现断言 / 理由 |
| --- | --- | --- |
| PC 登录页无 emoji | **行为化** | 挂载真实 `LoginScreen`，渲染文本不匹配 `\p{Extended_Pictographic}`。 |
| PC 无霓虹青 `#00d4ff` / rgb | **保留** | 颜色是 CSS 属性；jsdom 不注入 SFC `<style>`，`getComputedStyle` 拿不到。 |
| PC 无旧营销文案 | **行为化** | 渲染文本不含 `3000+/40+/98%/API 接口/业务模块/旧系统兼容`。 |
| PC 保留内联 SVG + 品牌标签 | **行为化** | 挂载后 `svg` 数量 > 0，文本含三枚标签。 |
| PC 登录按钮单一主色实色 | **保留** | CSS 属性，行为层不可观测。 |
| 移动登录页无霓虹青/渐变 | **保留** | 颜色是 CSS；且 `mobile/src/pages/login/login.vue` 是 uni-app 页面，桌面 vitest 无法挂载。 |
| 移动登录按钮单一主色实色 | **保留** | 同上。 |
| 移动品牌渐变 `--ai-gradient-brand` | **保留** | `App.vue` 的全局 CSS 变量，行为层取不到计算值。 |

保留的源码断言一律经 `norm()` 折叠空白；`ruleBlock` 改为 `selector\s*\{` 正则，格式化不再造成假红。

## 3. 改坏行为注入（必红，字节还原）

| 文件 | 改坏 | 结果 | 还原 |
| --- | --- | --- | --- |
| `AccountManagementView.vue` | `aria-label="账号概览"` → `账号信息` | ② 红 | SHA 一致 |
| `AccountManagementView.vue` | `@retry="reloadAccounts"` → `@retry="() => {}"` | ③ 红（refetch 0 次） | SHA 一致 |
| `AccountManagementView.vue` | `to="/org/directory"` → `/org/directory-x` | ⑥ 红 | SHA 一致 |
| `LoginScreen.vue` | 副标题追加 `🔒` | emoji 用例红 | SHA 一致 |
| `LoginScreen.vue` | 能力标签「数据洞察」→「数据看板」 | 品牌要素用例红 | SHA 一致（首次还原遇 Windows 文件映射占用失败，重试后还原，`git diff` 为空） |

## 4. 格式无关证明（只改空白/引号）

- R41：`<section class="o2-card am-overview" role="region" aria-label="账号概览">` → `<section  class='o2-card am-overview'   role="region"   aria-label="账号概览" >`。旧 needle `indexOf` 必红；② 行为用例绿；源文件 SHA 还原。
- login：`.login-btn {` → `.login-btn{`、`background: var(--color-primary);` → `background:var(--color-primary);`。旧 `ruleBlock`（`indexOf('.login-btn {')`）必红；归一化后规则/背景命中；整文件 8 条全绿；SHA 还原。

## 5. 门禁 exit code

- 定向 vitest（两个文件）：`16 passed`，EXIT 0
- `pnpm typecheck`（oa4rust 根）：EXIT 0（desktop `tsc --noEmit` Done）
- `pnpm test`（全量）：**365 files / 2695 tests passed**，EXIT 0
- `node scripts/check-docs-integrity.mjs`：EXIT 0，58 份 solutions、失效 0、tracked 7380

（过程记录：执行期间另一位成员的未跟踪测试文件曾使共享工作树瞬时红——`CollectView.behavior.contract.test.ts` 语法错、`R29.approvalCc.behavior.test.ts` 类型错；这些文件不在本单范围且当时正在被并发修改，未触碰。对方完成后重跑，上述门禁全部 EXIT 0。）

## 6. 变更

- M 上述两个测试文件；新增本 note。
- 产品代码零改动：注入实验后按字节还原（上表 SHA 一致），未 `git add` / `commit` / `push`，未碰 `.local.keys`。
