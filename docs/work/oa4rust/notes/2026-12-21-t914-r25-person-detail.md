# R25 人员详情深链：源码文本断言转挂载行为断言（T914）

- 日期：2026-12-21
- 范围：`oa4rust/frontend/apps/desktop/src/views/R25.personDetail.contract.test.ts`（只改这一份测试）
- 选行：**note 152 第 51 行** `apps/desktop/src/views/R25.personDetail.contract.test.ts`（M 档：154 行 / 26 断言 / 1 变异）。
- 理由：真实对象是可挂载视图，且已有同视图的挂载 harness（`PersonDetailView.email.contract.test.ts`，t666）；
  在途文件只有 `packages/apis/src/index.ts`，本族不涉及。
- 顺带核查过、因已收敛或不可行为化而跳过的行：R49.pcLabels（t862 已改真数据）、reducedMotion / aiDesignTokens（CSS 令牌层，jsdom 不可观测）、loadingA11y（note 171）、R579（t853 已全行为）。note 152 未编辑。

## 1. 逐条判断（原 6 个 it）

| 原断言 | 分类 | 处置 |
|---|---|---|
| ① 三分区锚点存在且顺序正确 + 根 testid | 可行为化 | **改行为**：挂载后 `[role=region]` 的 aria-label 前三个依序为「基本信息 / 身份与角色 / 返回通讯录」，根 testid 在。 |
| ② 基本信息按名字段 + 禁 split/parts + `textOrDash` 兜底 | 混合 | 字段改为**渲染真值断言**（姓名/账号/部门/手机号/邮箱逐行读 dd）；「禁 split/parts」是**不存在性** ⇒ 保留源码守卫并写理由；`textOrDash('')/'   '` 的兜底是纯函数行为，保留。 |
| ③ 身份与角色三列表渲染、非空壳 | 可行为化 | **改行为**：`identityList/roleList/unitList` 真值渲染成「员工、主管 / 管理员 / 研发部」；同样保留禁 split 的负向守卫。 |
| ④ 返回分区交互 + 四态（alert/status/加载/空/不造假） | 可行为化 | **改行为**：返回链接 href=/org/directory；刷新按钮真调 refetch；错误态 role=alert 带原文且重试有效；加载态 role=status「加载中」；空态 role=status；全文无「操作成功/保存成功」。拆成独立 it（交互与四态各一条）。 |
| ⑤ id 域一致：route.params.id 按名直传门面、禁 api 字面、id 伪造 | 混合 | **改行为**：挂载后实测 `POST /person/detail/p-1`；门面真调用断言保留；「禁 api 字面量」是不存在性 ⇒ 保留源码守卫并写理由；精确 `computed` 正则删除（被实际请求覆盖）。 |
| ⑥ main.ts person 路由真改 component、别名/兜底零回归 | 不可行为化 | **保留源码判据**：main.ts 有启动副作用不可 import（已在用例标题写理由）。 |

**内存变异**：本文件 t857 已删过 `textOrDash` 的变异元测试（注释仍在），本轮保持删除，覆盖者 = 外部注入证明（§2）。

## 2. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `PersonDetailView.vue` 的邮箱行注入成读 `detail.phone`：

```
× 基本信息按名取自门面数据并渲染真值
AssertionError: expected '010-1' to be 'zhang@example.test'
```

还原后 `PersonDetailView.vue` SHA256 前后一致：

```
D6DCA0D295E8B5333B4957D2D461A5E576049A366687BB5AE58A2C1086FFAA60
```

## 3. 格式无关证明（只改空白）

把 `{{ textOrDash(detail.email) }}` 改成 `{{ textOrDash( detail.email ) }}`：

- 挂载行为用例仍 **7 passed**；
- 旧 needle `toContain('textOrDash(detail.email)')` 命中 **False** ⇒ 旧断言必红。

随后还原，SHA 回到 `D6DCA0D2…`。

## 4. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/R25.personDetail.contract.test.ts` | 0 | 7 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未编辑 note 152；未碰 `.local.keys`；未 git add/commit/push。
