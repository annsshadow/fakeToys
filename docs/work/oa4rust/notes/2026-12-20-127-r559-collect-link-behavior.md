# R559 收藏链接解析：源码守卫 + 变异元测试收成挂载行为（T770）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R559.collectLinkResolve.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。
- 选它的理由：note 088 里是 P1、对象集中在 url 一列、已有 CollectView 行为 harness
  （`CollectView.behavior.contract.test.ts`，R515/t670），且三条内存变异元测试可以一次收干净。风险低（只改测试）。

## 1. 逐条判断（原 7 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| ① 外链仍渲染可点 `<a>`，class 与 `:title` 同标签 | 可行为化 | **改行为**：真挂载后 `a.collect-link` 的 `href`/`title` 等于原文、`target="_blank"`。 |
| ② 站内相对路径不可点、保留原文、标「移动端页面」 | 可行为化 | **改行为**：`.collect-internal` 不是 `A`、无 `href`、文本含「移动端页面」与原 url。 |
| ③ 空 url 仍显示「—」 | 可行为化 | **改行为**：空值行文本含「—」。 |
| ④ R525:31 正则仍命中 | 冗余 | **删除**：覆盖者 = 上面的行为 ①（它守的就是外链 `:title` 绑定，DOM 断言比正则更强）。 |
| ⑤–⑦ 内存变异反证（把站内改成 `a` / 删标注 / 删 `:title`，再对守卫计分） | 元测试 | **删除**：覆盖者 = 外部注入证明（§2）。 |

**不可行为化：0 条。** 原四条源码守卫与三条变异元测试全部收净，只剩一支真挂载用例。

## 2. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `CollectView.vue` 外链分支的 `v-if="isExternalUrl(row.url)"` 注入成 `v-if="false"`：

```
× 外链可点且 href/title 为原文；站内不可点并标注「移动端页面」；空值显示「—」
AssertionError: 外链没有渲染成可点 <a>: expected null not to be null
```

还原后 `CollectView.vue` SHA256 前后一致：

```
C08157D98F49FE560BF0E3CE6C5A1CA79AFE810122035422D4AADEB5AE2C7A70
```

## 3. 格式无关证明（只改引号）

把 `class="collect-link"` 改成单引号：

- 挂载行为用例仍 **1 passed**（DOM class 值不变）；
- 旧 R525 正则 `/class="collect-link"[^>]*:title="String\(row\.url\)"/` 命中 **False**
  ⇒ 原 ④ 必红（也是判它冗余的依据）。

随后还原，SHA 回到 `C08157D9…`。

## 4. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/R559.collectLinkResolve.contract.test.ts` | 0 | 1 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
