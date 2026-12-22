# captchaRefreshA11y：LoginScreen 验证码刷新无障碍断言转行为断言（T707）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/utils/captchaRefreshA11y.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。能行为化的改行为断言；不可行为化的保留并写理由；被覆盖的冗余删除并注明覆盖者。

## 1. 逐条判断（原 6 条源码断言）

| 原断言 | 分类 | 处置 |
|---|---|---|
| 存在验证码刷新控件（防空跑） | 可行为化 | 改行为：登录失败（captcha）后验证码区出现刷新按钮（找不到即抛） |
| 刷新控件是原生 `<button>` | 可行为化 | 改行为：`button.tagName === 'BUTTON'` |
| 显式 `type="button"`（不误触登录提交） | 可行为化 | 改行为：`getAttribute('type') === 'button'` |
| 非空可访问名（`aria-label`） | 可行为化 | 改行为：`aria-label` 非空（DOM 属性） |
| 不存在鼠标专属的可点击图片（img 不带 `@click`） | 可行为化 | 改行为：对 `img` 派发**不冒泡**的 click，`fetch` 计数不变（img 自己没有监听器；冒泡到父 button 才是设计路径） |
| 验证码图片保留 `alt`（1.1.1） | 可行为化 | 改行为：`img.getAttribute('alt')` 非空 |

**全部可行为化** ⇒ 旧源码断言整族删除；覆盖者就是本文件的两支行为用例。

## 2. 新行为用例

`mountWithCaptcha()`：按 note 085 的 `loginVisualFacade` harness 挂载真实 `LoginScreen`（mock sdk / sdk-vue / vue-router），填用户名口令后提交表单；`session.login` 拒绝并带 `captcha` 字样，页面因此显示验证码区并自动取一次验证码（`fetch` 被 `vi.stubGlobal` 记录）。

1. **原生 button + type + 名 + 真刷新**：按钮标签/属性断言；`button.click()` 后 `fetch` 恰好 +1；验证码 `img.src` 变成 `data:image/png;base64,AAA`。
2. **图片不是鼠标专属入口 + alt**：`img.alt` 非空；对 `img` 发不冒泡 click ⇒ `fetch` 计数不变。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

删掉 `LoginScreen.vue` 刷新按钮上的 `@click="refreshCaptcha"`：

```
× 登录失败（captcha）后出现原生 button：type=button、有可访问名、点击真的刷新
AssertionError: 点击刷新控件没有重新取验证码: expected 1 to be 2
```

还原后 `LoginScreen.vue` SHA256 前后一致：

```
EF06CE3F39B71CC33587CE788EEAB693EB0AC0E8FD87C25B5D21D8EF02369DBC
```

## 4. 格式无关证明（只改引号）

把 `@click="refreshCaptcha"` 改成单引号：

- 行为用例仍 **2 passed**（Vue 对单引号同样解析，DOM 行为不变）；
- 旧的定位判据 `refreshControls()`（`tagsContaining('@click="refreshCaptcha"')`）命中 **0** ⇒ 旧断言必红。

随后还原，SHA 回到 `EF06CE3F…`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/utils/captchaRefreshA11y.contract.test.ts` | 0 | 2 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量，以省时间。）

## 6. 边界

- 只改了这份测试；产品代码零改动（注入实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
