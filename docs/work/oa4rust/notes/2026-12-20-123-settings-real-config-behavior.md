# Settings 系统参数真实读写：源码文本断言 → 真挂载行为测试（t756）

- 尝试：attempt 2，`attempt_id = ca63096f-8cea-41d9-a4a7-a70c16f58158`
- 盘点行：note 088 第 147 行 `apps/desktop/src/views/Settings.real-config.test.ts`（对象 `Settings.vue`，9 条源码断言，P0，可行为化=是）

## 为什么改

旧文件只读 `Settings.vue` 源码，对 `toContain` 做匹配（9 条）。它能被注释、字符串、无关代码满足，却测不到页面是否真的挂载、是否真的发请求、装载是否真的按类型还原。

## 换成什么

同文件改为真挂载 `Settings`（`@vitest-environment jsdom` + `createApp`），mock `@oa4rust/sdk` 传输层（记录 GET/POST）与 `../utils/toast`：

1. 预览横幅/假保存文案不出现在 DOM（原 3 条负向断言的 DOM 版），并确认设置头渲染。
2. 挂载即 `GET /config/system`；提交当前分组表单 → `POST /config`，body 含 `configs` 数组，成功 toast。
3. 读端返回 `systemName='真实系统'`、`minPwdLen='12'`、`allowRegister='true'`：基础配置输入框显示文本；切到安全设置后数字框为 `12`、布尔下拉选中「是」；保存后 `configs` 里 `minPwdLen` 与 `allowRegister` 的 `value` 都是字符串（`'12'`、`'true'`）。

断言判据只有真实 DOM 与真实请求，不再匹配源码文本。

## 可证伪

- 注入：`Settings.vue` 中 `value: String(value)` → `value`（数字不再字符串化）→ 只有 ③ 失败（`toContainEqual` 不匹配）。还原后 SHA256 前后均 `FC9792CC6CCA2158B3D7012C7AA7CBC63A03C57B04BBEBBE07FF3EC1A96CF53C`，`git status` 干净。
- 格式无关：把 `typeof cur === 'number'` 改成多空格、`onMounted(loadCfg)` 改成 `onMounted( loadCfg )`（纯空白，语义不变）→ 旧源码测试 ②③ 红，新行为测试 3/3 绿。随后 `git checkout` 还原，SHA 同上。

## 门禁

- 定向 `npx vitest run src/views/Settings.real-config.test.ts` → 3 passed。
- `npx tsc --noEmit` → exit 0；`node scripts/check-docs-integrity.mjs` → exit 0。
- 未 `git add`/commit/push；未触碰 `.local.keys`。
