# R511 全局搜索三域：33 条断言收口为挂载行为（T858）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R511.searchDomains.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091（以及 note 152 的 M/L 清单口径）。
- 文件状态：`git ls-files` 确认已跟踪；开工时 `git status` 对该文件无输出（无冲突）。

## 1. 原文件断言清单（分段读出的行号）

| 段 | 行号 | 原断言 | 性质 |
|---|---|---|---|
| ① | 94-103 | 三个新 tab 的 `<summary role="tab">` 与 `results.filter(x=>x.type==='…')`、三组默认折叠 | 源码文本 |
| ② | 105-109 | 6 条 `.result-item` 都带 role/tabindex/click/enter/space | 源码文本 |
| ③ | 111-120 | `openResult` 里三条 `router.push` 的去向 | 源码文本 |
| ④ | 122-128 | `doSearch` 解包三域 + `Array.isArray` 兜底 | 源码文本 |
| ⑤ | 130-135 | 「共 N 条」与五域计数 | 源码文本 |
| ⑥ | 137-142 | 既有 tab 文案与 `role=tablist` | 源码文本 |
| ⑦ | 144-147 | 副标题三域 + 占位符 | 源码文本 |
| ⑧ | 149-155 | 内存变异：删 docList 解包 → ④ 失守 | 变异元测试 |
| ⑨ | 157-165 | 内存变异：结果行去掉属性 → ② 失守 | 变异元测试 |
| ⑩ | 167-172 | 内存变异：删副标题追加 → ⑦ 失守 | 变异元测试 |
| ⑪ | 224-237 | 运行时：三域真渲染、摘要五域计数、组织行无 PII | 已是行为 |
| ⑫ | 239-257 | 运行时：点击/Enter 去向，design 不可跳 | 已是行为 |

## 2. 逐条处置

| 原意 | 处置 | 覆盖者 / 理由 |
|---|---|---|
| ① 三组 tab 默认折叠 + 分域过滤 | **改行为** | ⑬：三组 `<details>` 都无 `open`，且各自只含本域行（文档组含季度报销制度、不含报销流程，流程/组织同理） |
| ② 结果行可点 + 键盘 | **改行为** | ⑭：每条 `.result-item` 的 `role=button` / `tabindex=0` 为 DOM 事实；Space 与 Enter 都真的激活（路由改变） |
| ③ 三种去向 | **已由 ⑫ 覆盖** | ⑫ 断言 doc→详情、process→待办、org→人员详情，design 不跳 |
| ④ 三域解包 + 缺键兜底 | **已由 ⑪ 覆盖** | ⑪ 断言三域数据都渲染出来；缺键兜底本身在源码里，但「渲染不出」会当场红 |
| ⑤ 摘要与五域计数 | **已由 ⑪ 覆盖** | ⑪ 断言「共 5 条」与五域各 1 |
| ⑥ 既有 tab 文案与 tablist | **改行为** | ⑮：DOM 里 `role=tablist` 与三个既有 summary 文案 |
| ⑦ 三域副标题与占位符 | **改行为** | ⑮：渲染文本含三域、input 的 placeholder 含「搜索文档、流程、组织」 |
| ⑧⑨⑩ 内存变异元测试 | **删除** | 覆盖者 = 外部注入证明（§3） |

**不可断言而保留的：0 条。** 纯模板接线不再需要源码正则：所有原意都有 DOM/路由断言。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `SearchApp.vue` 里文档域的类型改成 `type: 'docx'`（文档行不再进「文档」组）：

```
× ⑪ 三组渲染真实信封数据，摘要显示五域条数，组织行不回显手机号/邮箱
× ⑫ 文档行点击跳详情、流程行 Enter 跳待办、组织行跳账号管理；design 行不可跳
× ⑬ 三组 tab 默认折叠，且每组只含自己那一域的行
AssertionError: expected '文档' to contain '季度报销制度'
```

还原后 `SearchApp.vue` SHA256 前后一致：

```
A1C7ECEC16E22856ABF0C6DFB56F0DF688D6F8D0792C91D245284A01A67A4EDA
```

## 4. 格式无关证明（只改空白）

把文档组的 `results.filter(x=>x.type==='doc')` 重排成 `results.filter(x => x.type === 'doc')`（只加空格）：

- 挂载行为用例仍 **5 passed**；
- 旧 needle `results.filter(x=>x.type==='doc')` 命中 **False** ⇒ 原 ① 的字面断言必红。

随后还原，SHA 回到 `A1C7ECEC…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/R511.searchDomains.contract.test.ts` | 0 | 5 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
