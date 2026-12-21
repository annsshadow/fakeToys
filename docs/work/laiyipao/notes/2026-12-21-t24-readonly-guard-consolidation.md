# t24 laiyipao-admin readonly 守卫收口评估（写入口盘点）

- 任务：t24（2026-12-21）
- 范围：`laiyipao/admin/src/views/*.vue` 的 `isReadonly` 使用，以及 `@/api` 中 19 个写 API 的全部调用点
- 结论：**维持逐函数守卫，不做运行时代码收口**。重复度是「26 行单行守卫、无分支逻辑」；收口成
  composable/包装器既不减少调用点的改动，又引入间接层与类型噪声；API 层拦截需要全局可变角色态，
  并把「静默返回」改成「抛错」，会改变现有行为，风险更大。
- 改动：只补了 `admin/tests/RecomputesView.test.ts` 的可写路径常驻用例，未改业务代码。

## 1. 盘点：写入口与守卫

`@/api` 共 19 个写 API：
`updateLevel`、`regenerateLevels`、`updateLevelWaves`、`updateSkill`、`banUser`、`unbanUser`、
`grantUser`、`resetPlayerPassword`、`setRecomputeMode`、`deleteDefense`、`updateShopItem`、
`createAnnouncement`、`updateAnnouncement`、`deleteAnnouncement`、`createRedeemCode`、
`createRedeemCodesBatch`、`setRedeemCodeEnabled`、`updateRedeemCode`、`updateSeason`。

25 个调用点，全部落在带函数级 `if (isReadonly.value) return` 的函数内（t20 精确扫描）：

| 视图 | 写 API 调用点 | 函数级守卫行 |
|---|---|---|
| ContentView | 8 | 6 |
| LevelsView | 4 | 5 |
| UsersView | 4 | 4 |
| EconomyView | 4 | 3 |
| SkillsView | 2 | 2 |
| DefensesView | 1 | 1 |
| RecomputesView | 1 | 1 |
| SeasonsView | 1（applyPatch，另有 2 个调用方守卫） | 3 |
| BattlesView | 0 | 1 |
| **合计** | **25** | **26** |

未接入 `useAdminRole` 的视图（Dashboard / Equipment / Retention / Wiki）只调用 `fetch*` 只读 API，
LoginView 只有 `adminLogin`。**没有「只在模板隐藏、函数可直接调用」的写入口残留。**

## 2. 收口方案评估

| 方案 | 收益 | 代价 / 风险 | 结论 |
|---|---|---|---|
| A. composable / 包装器 `withReadonlyGuard(fn)` | 守卫逻辑单点 | 每个调用点仍要包一层；可变参数 + Promise 泛型带来类型噪声，可读性下降；测试 mock `@/api` 不受影响 | 不值得 |
| B. API 层统一拦截（client.ts） | 无需逐函数写 | 角色态在 AdminLayout `provide`，API 层无上下文，需模块级可变 flag；现语义是静默 return，改抛错会变 UI 行为；测试全 mock `@/api` 覆盖不到；误拦登录等非写路径 | 风险大，不做 |
| C. 模板 v-if / 菜单隐藏 | 界面提示 | 不是权限边界（t13 的出发点） | 不能替代 |
| D. 静态契约测试（源码扫描 ratchet） | 行为不变、能防新增漏网写入口 | 基于文本启发式，格式变化易脆 | 可选，本次未实现 |

## 3. 决定与理由

- 保留逐函数守卫：一行、就地、显式。`isReadonly` 只是界面提前提示，服务端
  `requireAdmin` + `requireWritable()` 才是真正的权限边界（见 t960 授权审计）。
- 防回归优先补「可写路径仍可写」的常驻用例，而不是重构守卫：本次补了 RecomputesView，
  SeasonsView 已有可写/只读两条。
- 新增写入口的约定：函数首行守卫 + readonly / 可写两条用例。
- 若后续想上 ratchet，方案 D 比 A/B 更划算，但要先接受文本扫描的脆性。

## 4. 本次改动与反证

- `admin/tests/RecomputesView.test.ts`：新增「可写账号调用 switchMode：先弹确认，再以目标档位发一次写请求」，
  断言 `ElMessageBox.confirm` 1 次、`setRecomputeMode` 1 次且参数为 `'off'`；保留原只读用例。
- 注入反证：临时把守卫改成 `if (true) return` → 新用例精确变红（confirm 未被调用）、只读用例仍绿；
  还原后 31/31 复绿，`git diff` 为空。
