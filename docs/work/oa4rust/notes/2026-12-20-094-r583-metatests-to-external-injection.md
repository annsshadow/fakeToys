# R583 考勤 dev 工具闸：元测试删除 + 外部注入（t727）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 文件：`oa4rust/frontend/apps/desktop/src/views/R583.attendanceDevToolsGate.contract.test.ts`

## 1. 逐条判断

| it | 断言对象 | 判断 | 处置 |
|---|---|---|---|
| 1-8（EndpointFold、8 个分组插槽、84 个 `.eb`、showAdvanced 消失、30 个 handler、副标题、viewMore、业务入口） | `AttendanceApp.vue` 的模板/函数源码 | **不可行为化（本轮）**：行为化需要整页挂载 AttendanceApp（约 2400 行、依赖极多；本会话里最大的视图之一）。这些断言守的是**构建期 dev 守卫**（`import.meta.env.DEV` 下才渲染调试按钮），jsdom 里也只能渲染出 dev 分支。 | **保留**，理由如上 |
| 反证⑥-⑨（内置 mutate 元测试） | 对源码字符串做替换后断言 failuresOf 抓到 | 可被**外部注入**替代 | **已删除**，覆盖者 = 外部注入证明（见 §2） |

## 2. 外部注入证明（替代内置 meta-test）

从 `AttendanceApp.vue` 删掉一个 `<button class="eb">` 行（第 19 行）：

```
R583 基线：Tests 9 passed (9)
注入后：  Tests 2 failed | 7 passed (9)   （基线 it 与 ③84 个 .eb 都红，报 +83）
AttendanceApp.vue 还原后 SHA256 一致（restore_equal=True），复跑 9 passed
```

## 3. 格式无关证明

**未产出**：本族没有可留下的行为断言（8 条都是源码文本/构建期守卫），「旧 needle 红、行为断言绿」的对照缺后者。如实记录，不冒充。

## 4. 门禁退出码

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R583） | 0（9 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
| `pnpm test` 全量 | 按任务约定不跑 |
