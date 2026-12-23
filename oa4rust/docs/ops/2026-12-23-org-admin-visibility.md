# t196：person/{flag} 收敛后的管理页权限提示与授权展示名

- 元数据补录（t267）：任务 t196 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（:3） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（原台账未给 PASS/FAIL）

日期：2026-12-23 · 任务：t196 · 依赖：t188（身份同族修复）

## 问题

1. `/org/accounts`（AccountManagementView）与 `/org/directory`（OrgDirectoryView）不在 `/admin` 路由下，
   后端人员管理类接口对普通账号返回 403；页面把 403 当普通错误或空列表，普通用户看到的是原始错误或
   「暂无数据」，无法区分「没有权限」与「真的没有数据」。
2. 授权列表（`/person/empower/list/currentperson`、`/person/empower/list/to` 及 enable 变体）只返回
   from_person/to_person 原始标识；前端 `Personal.vue` 直接渲染 id（`e.toName || e.fromName || e.id`，
   而 toName/fromName 后端从未返回）。

## 改动

- `frontend/apps/desktop/src/views/adminAccess.ts`（新增）：`ADMIN_ONLY_HINT` 与 `isForbiddenError`
  （ApiError.status===403 / Forbidden / ExceptionAccessDenied / 文本 403）。
- `AccountManagementView.vue`：403 时不再显示原始错误，AsyncState 内渲染
  `am-admin-required` 空态（需要管理员权限 + 联系方式），「暂无账号数据」只在非 403 时出现。
- `OrgDirectoryView.vue`：403 时渲染 `od-admin-required` 提示条，部门/人员空态在 403 时不再假装「暂无数据」。
- `Personal.vue`：授权项展示 `person_name`（兼容 personName/toName/fromName），缺失时显示「未知用户」，
  不再把原始 id 渲染给用户。
- `backend/crates/empower/src/lib.rs`：新增 `EmpowerInfoNamed`（`#[serde(flatten)]` 保留原字段 +
  `person_name`）；四类列表查询用相关子查询从 `auth_person.name` 取展示名，展示名缺失时不下发该键。
- `backend/crates/empower/src/tests.rs`：序列化单测（扁平化、person_name 存在/省略）。

## 验证

- RED：`R680.orgAdminVisibility.contract.test.ts` 先失败（adminAccess 模块与标记缺失）。
- GREEN：R680 5/5；相关 13 个前端契约文件 77/77；`pnpm --filter @oa4rust/desktop typecheck` 通过。
- 后端：容器 `oa4rust-t8-fixed` 内 `cargo test -p empower` 6 passed；`cargo fmt -p empower --check`、
  `cargo clippy -p empower --all-targets` 通过。

## 结果（t267 补录）

原台账无独立结果节，按「验证」节归纳（未新增读数）：R680 5/5；相关 13 个前端契约文件 77/77；desktop typecheck 通过；容器内 `cargo test -p empower` 6 passed、`cargo fmt --check` 通过。

## 遗留

- 两个页面仍可直接打开，只是明确提示权限；未改为 `/admin` 专用路由（任务允许两种方案，选择保持页面骨架）。
- `person_name` 通过 `auth_person.unique_id` 相关子查询解析；empower 行若是历史 id 形式，展示名会缺失并回退
  「未知用户」（不泄露 id）。更彻底的 Session 身份拆分见 t185/t189 矩阵。
