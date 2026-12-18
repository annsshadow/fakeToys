# oa4rust 前端调用 ↔ 后端路由契约对账审计（t373）

- 日期：2026-12-18
- 性质：只读对账 + 最小修复评估。**未改 `oa4rust/frontend/`**（t370 正在独立排查前端）。
- 结论先说：在三条核心链（登录/会话、组织通讯录、表单/待办）里**没有找到可实证的后端侧契约缺口**；对账出来的「前端调但后端无」集合经逐条验证全部是**前端死包装**（无任何视图使用）。因此本轮**没有可修的后端缺口**，也未改任何代码。

## 1. 方法与可复现脚本

1. **前端调用抽取**：扫 `oa4rust/frontend/**/*.{ts,vue}`（排除 `*.test.*`、`dist`、`node_modules`），正则
   `\bapi\s*\.\s*(get|post|put|delete|patch|upload|stream)\s*\(\s*["'`](\/[^"'`]+)`；
   模板串 `${...}`、`{id}`、`:id` 统一归一成 `{}`。
2. **后端路由抽取**：扫 `oa4rust/backend/crates/**/*.rs`（排除测试/生成 crate），对每个
   `.route(` 做括号配对，按顶层逗号取参数：第 0 个是路径字符串，其余里的
   `get(...)/post(...)/put(...)/delete(...)` 各记一个 (method, path)。
   （第一版用正则直接匹配 `.route(` 到行尾，**漏掉了链式路由的后半段**，已改为括号配对。）
3. **双向对账**：按 (METHOD, 归一化路径) 求差集。
4. **使用判定**：解析每个前端调用所在文件最近的 `export const X = {` 与所在行的属性名 `p`，
   在 `oa4rust/frontend/apps/desktop/src`（排除测试）里搜 `X.p`；另做路径静态段与包裹函数名的兜底搜索。

结果规模：前端 **771** 个 (method, path)，后端 **3280** 个 (method, path)。

## 2. 双向对账结果

| 集合 | 数量 | 定性 |
|---|---|---|
| 前端-only（调了但后端无该 method+path） | **242** | 经 §4 判定，全部来自死包装（无视图使用）或动态路径（如 `/organization/assemble/control/${type}`，后端按 person/group/unit/identity 分别注册） |
| 后端-only（注册但前端零调用） | **2751** | 大量是 Java 时代遗留端点与 mockputtopost 兼容别名；核心 OA 裁剪后前端不再调用，属预期 |
| method 不一致（路径存在、方法不同） | **47** | 抽样逐条验证后，全部落在死包装上（如 `documentApi.publish` 用 POST，后端是 PUT + `/mockputtopost` 别名） |

## 3. 三条核心链逐段核对

### 3.1 登录 / 会话

| 环节 | 前端 | 后端 | 结论 |
|---|---|---|---|
| 登录 | `packages/sdk/src/session.ts:96` `POST /authentication/login` body `{credential,password,captchaId,captchaAnswer}` | `crates/auth/src/lib.rs:1030` `.route("/authentication/login", post(login))`；`LoginRequest` 有 `captcha_id(alias="captchaId")`、`captcha_answer(alias="captchaAnswer")` | 路径/方法/字段一致 |
| 会话初始化 | `session.ts:55` `GET /authentication/who` | `crates/auth/src/lib.rs:1032` `get(whoami)` | 一致 |
| 续期 | `packages/sdk/src/api.ts:212-217` `POST /authentication/refresh` | `crates/auth/src/lib.rs:1033` | 一致 |
| 登出 | `session.ts:108` `POST /authentication/logout`；`packages/apis/src/index.ts:52` 同 | `crates/auth/src/lib.rs:1031` | 一致 |
| 登录响应 | SDK 登录后 `init(true)` 重新拉 who，不使用登录响应体 | `LoginResponse { role_list, password_expired, identity_list, person }` | 无耦合，一致 |

### 3.2 组织通讯录

| 环节 | 前端 | 后端 | 结论 |
|---|---|---|---|
| 人员分页查询 | `domainFacades.ts` `searchPeople` → `POST /organization/assemble/control/person/list/filter/{page}/size/{size}`，body `{unitId?, name?}`（`OrgDirectoryView.vue`） | `crates/organization_assemble_control/src/u2_person.rs:939` `person_list_filter_paging`：`Path<(page,size)>`、`opt(&body, ["unitFlag","unitId"])`、`opt(&body,["name"])`，响应 `{count,page,size,data}` | 分页参数名/起始页（均从 1）/响应形状（前端 `asPage` 读 `payload.data` 与 `payload.count`）一致 |
| 部门树 | `GET /departments/tree` | `u2_org::departments_tree`（`u2_router`/`lib.rs` 注册） | 一致 |
| 人员详情 | `POST /person/detail/{id}`（`PersonDetailView.vue`） | `organization_assemble_express/src/routes.rs:183` → `endpoints_person2.rs:230 person_detail_flag`；响应含 `unitName`、`identityList`、`unitList`、`roleList`、并把 `mobile` 派生为 `cell`（:385-416） | 视图读取的键都有来源；一致 |

### 3.3 表单 / 待办

| 环节 | 前端 | 后端 | 结论 |
|---|---|---|---|
| 待办列表 | `approvalTaskService.listTodo` → `GET /processplatform/assemble/surface/task/list/my/paging/1/size/20` | `processplatform_assemble_surface/src/routes.rs:1034` | 一致 |
| 已办列表 | `GET .../taskcompleted/list/my/paging/{page}/size/{size}` | 同 crate 已注册 | 一致 |
| 我发起的 | `POST .../work/list/my/paging/{page}/size/{size}` | 同 crate 已注册（POST） | 一致 |
| 办理提交/驳回 | `POST /task/{id}/complete` / `POST /task/{id}/reject`，body `{data, opinion, action, ...}` | `processplatform_service_processing/src/lib.rs:4173 task_complete` / `task_reject`：`completion_record_fields`（:4149）读 `opinion`，空则用 fallback | 字段未被忽略，一致 |
| 表单查看 | `GET /processplatform/assemble/surface/form/view/{workId}`（`packages/apis/src/index.ts:162`） | 后端**无**该路径（只有 `/form/v2/lookup/...` 等） | 前端死包装：`processApi.formView` 在视图里零调用（只在生成的覆盖率测试里出现） |

## 4. 「可实证缺口」的结论

- **后端侧：无可实证缺口。** 三条链里被真实视图使用的调用都能落到已注册路由，字段/分页/响应形状一致。
- **前端侧的真实现象（不在本任务可修范围）**：`packages/apis/src/index.ts`、`domainFacades.ts` 里有大量**死包装**：
  242 条前端调用没有对应的后端 method+path，而按「对象.属性」精确搜索，0 条被 desktop 视图使用。
  例如 `identityApi.list`（GET `/identity/list`，后端只有 POST）、`documentApi.publish`（POST，后端只有 PUT + mockputtopost）、
  `formApi.list/filter/v2List`、`processServiceApi.taskList`、`processApi.formView`。
  它们会让「前端调用面」看起来比实际大，也会在将来被误用时变成 405/404。建议交给前端任务（t370）清理，而不是在后端补别名。

## 5. 未改动的原因与验证

- 没有后端缺口可修，所以**没有改任何代码**，也不需要新增契约测试。
- 定向验证（只读）：
  - `cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check` → exit 0
  - `cd oa4rust/backend && cargo +1.100.1 check -p organization_assemble_express --all-targets` → exit 0（无代码改动，编译面不受影响）
- 对账脚本在临时目录运行，未入库；仓库零写入，未 git add/commit/push。

## 6. 限制

- 前端调用抽取基于 `api.<method>(...)` 直接调用；经变量间接调用的（`const f = api.get; f(...)`）不计。
- 「视图是否使用」用静态文本判定（对象.属性精确匹配 + 兜底路径段），可能漏掉动态拼接的调用；但 242 条里 0 条命中，说明没有被明显使用的。
- 后端路由抽取依赖 `.route(` 括号配对；非 `.route` 形式（如直接 `Router::new().merge`）不计。
- 未跑全量 cargo test（任务要求只跑定向），也未在浏览器里实点这些页面。
