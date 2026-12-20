# 2026-12-20 Personal.business 源码断言 → 行为断言（t720，note 088 P0）

## 来源与范围

- 来源：note 088:62 / note 110 §3 的 P0 族 `apps/desktop/src/views/Personal.business.contract.test.ts`（记 5 条源码断言，实测两个 describe 共 12 it）。
- 原契约两块：① 5 条 `readFileSync` + `toContain/toMatch` 模板文本断言；② R328 7 条用 `new Function` 从源码抠 `onSuccess`/`queryFn` body 执行（仍依赖精确源码文本、花括号配对、锚点字符串）。
- t720：同文件改写为 jsdom 真挂载 Personal.vue + mock api/vue-query/useSession/toast，用真实交互断言 DOM 语义与请求。产品代码零改动。

## 断言映射（原 12 it → 12 行为/守卫 it）

### describe 1：业务视图契约（6 it）
| 原源码断言 | 新断言 |
|---|---|
| 五个业务区块 + data-testid + 标题文本 | 真挂载后查 5 个 `[data-testid]` + `.textContent` 含 6 个标题 |
| 头像上传 + 信息列表控件 | DOM：`input[type=file]`、`[data-testid=personal-avatar]`、`ul.profile-info`、4 个 `.info-row` |
| 密码区是带提交按钮的表单 | DOM：`.pwd-form` 是 FORM、有 `button[type=submit]`、3 个 `input[type=password]` |
| 授权委托 tab + 记录列表 | DOM：2 个 `[role=tab]` 文本、mock 返回一条记录 → `ul.emp-list` 含「张三」 |
| 副标题不暴露 API 路径 | DOM：`.subtitle` 文本不含 `/api/`、全文不含「端点调试」 |
| 18 个端点调试 handler 函数定义不存在 | **保留文本否定守卫**（不可行为化：函数存在但未调用 vs 不存在，DOM 无差异），note 内写明理由 |

### describe 2：R328 D1/D2 契约（6 it，全行为化）
| 原源码提取执行 | 新行为断言 |
|---|---|
| D1 两处 onSuccess 均检查 type:error | 真 api.put 返回 error 信封 → 不弹成功、显示后端 message、表单未清空（任一处漏检都清空/误报） |
| D1 错误旧密码信封不弹成功/显示 message/不清空 | 同上 + 已知规则错误中文化（password length → 新密码长度需为 6-64 位） |
| D1 正确改密成功清空表单 | api.put 返回 success → toast.success('密码修改成功') + 表单清空 + 错误清空 |
| D2 双层信封 signatures[0].value 解包 | 真挂载 + mock 双层信封 → textarea.value === 'R328_SAVED_VALUE' |
| D2 空签名列表回空串 | mock 空列表 → textarea.value === '' |
| D2 写读端点链未回退 | H.gets 含 `/person/signature/list` + 真提交签名表单 → H.posts 含 `/person/signature/save` 及 body |
| D2 响应式同步（禁 setup 期快照） | deferred query：挂载初 textarea 空 → resolve 后 textarea 变 'LATE_VALUE'（一次性快照会永远留空） |

## 注入证明（外部，SHA 还原一致）

`Personal.vue` SHA256 前后均 `2640782E2398D7765F7547F16FEB5C862EB81D3F31AA02AF7311B8ED8AE3E886`。

| 注入 | 精确红 | 实测 |
|---|---|---|
| `data-testid="personal-empower"` → `personal-empower-x` | 区块 + 授权 tab 2 it | 2 failed / 10 passed |
| 签名解包 `sigs[0]?.value` → `sigs[0]?.name` | D2 解包 + 响应式 2 it | 2 failed / 10 passed |
| mutation onSuccess `if (resp?.type === 'error')` → `if (false)` | D1 错误信封 + 中文化 2 it | 2 failed / 10 passed |

三条均 EXIT=1，SHA 还原一致。

## 格式无关证明

`data-testid="personal-empower"` 双引号 → 单引号（Vue 模板等价，DOM 属性不变）：旧 needle True→False（旧源码文本断言会红），新行为断言 12 passed / 12，EXIT=0，SHA 还原一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `vitest run .../Personal.business.contract.test.ts` | 12 passed (12)，EXIT=0 |
| `pnpm typecheck`（7 workspace） | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | 失效 0，EXIT=0 |

未跑全量（按任务要求）。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/Personal.business.contract.test.ts`（同文件改写）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该族一行，标 t720）
- 本 note。

产品代码零改动；未 git 操作，未碰 `.local.keys`。
