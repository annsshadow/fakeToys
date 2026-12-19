# mocked e2e：个人中心设置写操作闭环（t531）

- 日期：2026-12-19
- 新增：`oa4rust/e2e-mocked/personal.write.spec.ts`（3 条）
- 运行：`cd oa4rust && pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/personal.write.spec.ts`

## 1. 取证：端点与响应形状（Personal.vue，file:line）

| 端点 | 调用点 | 形状 / 语义 |
|---|---|---|
| `GET /personal/info` | `:167-180` | 信封 `data` 里 `name/mobile/email` |
| `GET /person/signature/list` | `:148-151` | 签名原文 |
| `GET /person/empower/list/currentperson` | `:398-399` | 授权列表 |
| **`PUT /personal/update`（写）** | `:220-247`（`saveProfile`） | 只提交**改动字段**；成功 notice「资料已保存」+ `session.init(true)` + invalidate；失败或 `200+type:error` 写 `profileError` |
| **`PUT /person/password`（写）** | `:260-282`（`useMutation`） | body `{oldPassword,newPassword}`；`200+type:error` 走中文化文案并 toast、不清空表单；请求失败写 `pwdError` |

两个写操作的按钮都带 `:disabled`（`:46` 资料保存、`:73` 密码保存），并有 `profileSaving` / `pwdSaving` 守卫与 `finally`/`onSettled` 复位。

## 2. mocked 内容

`who`（admin 角色）+ `personal/info` 真实形状 + 写端点（300ms 延迟；资料成功/400「姓名已存在」；密码返回 200 但 `type:error` 且 message 为英文规则错误）+ catch-all。

## 3. 三条流程

1. **个人资料保存成功**：编辑资料 → 改名 → 保存；在途按钮禁用；恰好一次 `PUT /personal/update`，body **只含改动字段** `{name:'E2E 改名'}`；成功提示「资料已保存」，回到「编辑资料」态。
2. **个人资料保存失败**：400 信封 message「姓名已存在」→ `[data-oa-field-error]` 可见、表单保留、按钮恢复。
3. **修改密码业务失败**：`200 + type:error`（英文规则错误）→ 中文映射「新密码长度需为 6-64 位」、表单不清空、按钮恢复；body `{oldPassword,newPassword}` 正确。

## 4. 真实缺陷

**无**。Personal.vue 的写路径已有 busy 守卫、按钮禁用、信封错误处理与服务端文案回显。本单只补 mocked e2e 覆盖，不改产品代码。

## 5. 注入反证（还原 SHA 一致）

去掉资料保存的 `profileSaving` 守卫与提交按钮 `:disabled`（随后按 SHA256 还原一致）：

```
Error: 写请求在途时按钮必须禁用
expect(locator).toBeDisabled() failed
> 115 |   await expect(save, '写请求在途时按钮必须禁用').toBeDisabled()
1 failed
2 passed
```

GREEN：`3 passed (6.9s)`。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/personal.write.spec.ts` | EXIT=0（3 passed） |
| `pnpm typecheck` | EXIT=0 |
| `pnpm exec vitest run`（全量） | EXIT=0（357 files / 2664 tests） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
