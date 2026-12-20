# JPushApp.writeEnvelope：逐条判断并补挂载行为断言（T736）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/JPushApp.writeEnvelope.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。能行为化的改行为；不可行为化的保留并写一行理由；冗余删除并注明覆盖者。
- 与 t731/t690 共用 harness 形状：真挂载 `JPushApp` + `@oa4rust/sdk` / `@tanstack/vue-query` / `vue-router` / `../utils/toast` 的模块边界替身。

## 1. 逐条判断（原 29 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| 信封判定 6 条（`type:error`、`success:false`、`type:success`、`type:success+data`、缺省 type、`null/undefined/非对象`） | 混合 | 前四档的**产品后果**改行为（见下：错误不弹成功且透传原文；成功弹成功）。后两档**保留**：`null/undefined/非对象` 是防御分支，API 回执恒为对象、挂载面不可达；它们执行的是真实 helper。 |
| `jpushWrite` 十分支 × `type:error` | 不可行为化（本轮） | **保留**：逐支要驱动各自 `FormDialog` / 提示序列；它们共享的 envelope 后果已由挂载用例在真实 UI 上覆盖，逐支 URL 属源码面。 |
| `jpushSave success:false` / 成功提示 / `jpushDelete` confirm 取消零写 | 不可行为化（本轮） | **保留**：同上（需先经对应表单填 id）。 |
| `jpushUnbindNew` 两条 | 不可行为化（本轮） | **保留**：需 prompt 序列。 |
| `jpushCtrlWrite` 两条 | 不可行为化（本轮） | **保留**：需三段 prompt 序列。 |
| `sendWxTest` 三条（error / accepted / 无 flags） | 可行为化 | **改行为**（挂载：填三个输入、点「发送测试」，断言 POST 路径与提示）。 |
| `delDevice` 三条（error 保留行 / success 删行 / 取消零写） | 可行为化 | **改行为**（挂载：点行内删除，断言请求、行数与提示）。 |

**冗余删除：0 条**（没有断言被其它断言完全覆盖；行为用例是新增维度）。

## 2. 新增挂载行为（4 支）

1. `type:error`：点「解绑全部」⇒ 成功提示为空，错误提示含服务端原文 `R395后端拒绝`。
2. `type:success`：同一按钮 ⇒ 有成功提示、无错误提示。
3. 删除设备：`confirm=false` ⇒ 零 DELETE；失败 ⇒ 行保留且显示 `删除被拒`；成功 ⇒ DELETE `/jpush/core/entity/device/d-1` 且行消失。
4. 微信测试：`accepted:true` ⇒ 提示「已入队」且 POST 到 `/mpweixin/menu/test/send/to/p`；无 flags ⇒ 「已受理」；`type:error` ⇒ 既不提示入队也不提示受理，并显示 `微信被拒`。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `jpushWriteSucceeded` 注入成开头 `return true`（信封判定失效）：

- 挂载用例精确红：
  `× type:error：不弹成功，错误里是服务端原文`
  `AssertionError: expected [ '推送操作已提交' ] to deeply equal []`
- 同族显式红 21 条（含单测分支），证明这一判据是被整族依赖的。
- 还原后 `JPushApp.vue` SHA256 前后一致：
  `0230A82442A7136A88AC5CF0122F7EE8AFE12AC007B509585DC1D4CBA785C5E1`

## 4. 格式无关证明（做不到，如实写明）

本族旧判据不是字面 needle，而是**从 SFC 切出真实函数体再执行**。实测把视图里的
`api.get('/jpush/device/list')` 改成双引号后，整份（含旧 29 条）仍 **33 passed**。
也就是说它本来就对空白/引号不敏感；它脆弱的是**函数签名与结构**（`bodyOf('function …')`
找不到就抛），不是格式。因此「旧 needle 红、行为断言绿」这一半**无法制造**，
按任务要求如实记录，不伪造。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/JPushApp.writeEnvelope.contract.test.ts` | 0 | 33 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量。）

## 6. 边界

- 只改这份测试；产品代码零改动（注入实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
