# e2e-live 失败 2：密码不一致用例选择器过时（t355）

- 日期：2026-12-19（工作树取证时间 2026-12-18）
- 来源：e2e-live 首次实跑 run 50258064958（head e94644797）：44 passed / 2 failed / 17 skipped。
- 结论：**测试选择器过时，不是产品缺陷**。

## 1. 失败原文

```
e2e/live-gui-expanded.spec.ts:196:3 › live GUI - 错误处理 › 两次密码不一致时前端校验报错且不发写请求
Error: locator.fill: Test timeout of 60000ms exceeded → waiting for getByPlaceholder('请输入新密码')
```

## 2. 为什么是测试过时（只读证据）

`oa4rust/frontend/apps/desktop/src/views/Personal.vue` 的密码表单：

| 行 | 事实 |
|---|---|
| `:59` | `id="oldPwd"`，placeholder 仍是「请输入当前密码」 |
| `:64-65` | `<label for="newPwd">新密码</label>` + `id="newPwd"`，placeholder 已改为「6-64 位，含字母和数字」——**旧 placeholder「请输入新密码」已不存在** |
| `:68-69` | `<label for="confirmPwd">确认密码</label>` + `id="confirmPwd"`，placeholder「请再次输入」仍在 |
| `:73` | 保存按钮「保存修改」仍在 |
| `:285` → `:289` → `:292` | 校验顺序：请填写完整密码 → 两次密码不一致 → validateNewPassword 规则 |

spec 用 `getByPlaceholder('请输入新密码')` 定位，页面已无该 placeholder → 超时。
label 有 `for` 关联，`getByLabel('新密码')` 也可用；这里选更稳的 id 选择器。

## 3. 改动

`oa4rust/e2e/live-gui-expanded.spec.ts:204-205`（唯一改动）：

```diff
-    await page.getByPlaceholder('请输入新密码').fill('new-pass-a')
-    await page.getByPlaceholder('请再次输入').fill('new-pass-b')
+    // Personal.vue 的新密码 input 是 #newPwd（placeholder 已改为「6-64 位，含字母和数字」），
+    // 确认密码是 #confirmPwd。用 id 选择器，不依赖会漂的 placeholder 文案。
+    await page.locator('#newPwd').fill('new-pass-a')
+    await page.locator('#confirmPwd').fill('new-pass-b')
```

同文件 `:212`「密码表单填写不完整」用例**不受影响**：它只填当前密码（placeholder 未变）后点保存，断言「请填写完整密码」；未引用新密码/确认密码字段。

## 4. 自证（本机可做的部分）

- `cd oa4rust && pnpm exec playwright test --list --project=live-chromium` → `Total: 63 tests in 7 files`，exit 0（spec 可编译、用例仍被枚举）。
- 选择器逐一对照源码：`#newPwd` 在 `Personal.vue:65`、`#confirmPwd` 在 `:69`、`#oldPwd` 在 `:59`。
- **未验证**：没有在 Actions 上复跑，也没有本机实跑 live 用例（需要后端 + 前端 dev server + Chromium；本机不具备该组合）。修复后该用例是否能完整跑通（后续还依赖真实改密接口）未验证。
