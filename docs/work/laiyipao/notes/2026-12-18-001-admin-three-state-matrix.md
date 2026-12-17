# laiyipao admin 空/错/载三态矩阵（t239 建立，t242 收尾）

- 日期：2026-12-18
- 范围：`laiyipao/admin/src/views/` 全部页面 + 布局里的身份加载；`src/components/` 仅有 PageSkeleton / AiInsightCard / LoadErrorAlert。
- 口径：
  - **载**：请求进行中实际渲染什么（骨架屏 / 按钮 loading / 表格 loading）。
  - **空**：请求成功但 0 条时渲染什么。
  - **错**：请求失败时用户**最终**看到什么（toast 几秒后消失，不算持久错误态）。
  - 判定：`吞错` = catch 不改变 UI；`伪装空` = 失败后仍渲染普通空态；`静默成功` = 写失败仍提示成功；`loading 残留` = 失败后 loading 不清。
- 说明：任务里提到的 `AuditLogsView`、`ShopView`、`SettingsView` 在 admin 中**不是独立文件**：审计日志在 `ContentView` 的第三个 tab，商城在 `EconomyView`，没有 SettingsView。

## 矩阵

| 页面 | 区块 / 加载点 | 载入态 | 空态 | 错误态（实际表现） | 判定 |
|---|---|---|---|---|---|
| DashboardView | 权威看板（/admin/dashboard） | PageSkeleton | `v-if="data"` 整块不渲染 | `loadError` 持久 alert「后端不可达：…」+ toast；**无重试按钮** | 错误态可见，缺重试 |
| DashboardView | 反应伤害聚合（R18） | 无独立 loading | 「近 30 天无逐次反应伤害记录」 | `catch { damageImpact = null }` → 与空态同形，无提示 | 吞错（辅助维度，有意为之，注释已说明） |
| DashboardView | 战斗效率（R20） | 无独立 loading | 「近 30 天无战斗记录」 | `catch { efficiency = null }` → 与空态同形 | 吞错（同上，有意） |
| BattlesView | 战报列表 | PageSkeleton | `#empty`「没有匹配的战报」+ 清空筛选 | LoadErrorAlert + 重试，旧数据保留 | 已修（t239） |
| BattlesView | 详情抽屉 | 无 loading（打开即取） | N/A | toast，抽屉不打开 | 可接受 |
| BattlesView | 验真提交 | 按钮 loading | N/A | toast；成功后重拉列表（t207） | 可接受 |
| UsersView | 用户列表 | PageSkeleton | `#empty`「没有匹配的用户」+ 清空筛选 | LoadErrorAlert + 重试 | 已修（t239） |
| UsersView | 玩家详情抽屉 | `v-loading="detailLoading"`（finally 清） | 抽屉内各表 `#empty` | toast，抽屉内容 `detail=null` | 可接受（有 loading，无持久错误） |
| UsersView | 封禁/解封/发放/重置 | 无按钮 loading | N/A | toast 错误文案（不静默） | 可接受（无函数级 readonly 守卫另记） |
| DefensesView | 防线列表 | PageSkeleton | `#empty`「还没有人设置防线」+ 清空筛选 | LoadErrorAlert + 重试 | 已修（t239） |
| DefensesView | 挑战记录对话框 | 无表格 loading | `#empty` | LoadErrorAlert + 重试，旧数据保留 | 已修（t242） |
| DefensesView | 删除防线 | N/A | N/A | toast 错误 + 末页页码回收 | 好 |
| ContentView | 公告表 | PageSkeleton（loadAll） | `#empty`「暂无记录」+ 刷新公告 | LoadErrorAlert + 重试（旧数据保留） | 已修（t242） |
| ContentView | 兑换码表 | 同上 | `#empty` + 刷新 | LoadErrorAlert + 重试 | 已修（t242） |
| ContentView | 审计日志表 | 同上 | `#empty` + 刷新 | LoadErrorAlert + 重试 | 已修（t242） |
| ContentView | 使用记录对话框 | 无表格 loading | `el-empty` 暂无使用记录 | LoadErrorAlert + 重试 | 已修（t242） |
| ContentView | 公告/兑换码写操作 | 按钮 loading | N/A | toast 错误（不静默） | 好 |
| EconomyView | 商城/流水 | PageSkeleton | `#empty` | LoadErrorAlert + 重试 | 已修（t242） |
| EconomyView | 支付订单 | 无表格 loading | `el-empty` 暂无订单 | LoadErrorAlert + 重试 | 已修（t242） |
| EconomyView | 改价/限购/排序/上下架 | 无按钮 loading | N/A | toast；成功均 `load()` | 好（无函数级 readonly 守卫另记） |
| LevelsView | 关卡列表 | PageSkeleton | `#empty` + 清空筛选 | LoadErrorAlert + 重试 | 已修（t242） |
| LevelsView | 波次抽屉 | `waveLoading` → `el-empty`「加载中…」 | `el-empty` 空态文案 | LoadErrorAlert + 重试；finally 清 loading | 已修（t242） |
| LevelsView | 启停/编辑/重建/重生成 | 保存按钮 loading | N/A | toast | 好（无函数级 readonly 守卫另记） |
| SkillsView | 技能表 | PageSkeleton | `#empty`「技能表为空」 | LoadErrorAlert + 重试 | 已修（t242） |
| EquipmentView | 装备/宝石/皮肤 | PageSkeleton | 三个 tab 各有 `#empty` | LoadErrorAlert + 重试 | 已修（t242） |
| RecomputesView | 重算台账 | PageSkeleton | `#empty` | LoadErrorAlert + 重试 | 已修（t242） |
| RecomputesView | 统计总账 | `statsLoading` | summary=null 时文案 | `ElMessage.warning` + summary=null | 可接受（有区分，无重试） |
| RecomputesView | 重算档位 | 按钮 loading | N/A | `ElMessage.warning` + modeState=null | 可接受 |
| WikiView | 文档配置（/config） | `v-loading`（finally 清） | N/A | LoadErrorAlert + 重试（旧配置保留） | 已修（t242） |
| WikiView | 实战分布 / 推荐（辅助） | 无独立 loading | 空数组 | `catch { [] }` / `{ null }` | 吞错（辅助，有意，注释已说明） |
| LoginView | 登录表单 | 按钮 loading | N/A | 内联 `el-alert` + 错误文案 | 好（标准错误态） |
| AdminLayout | 管理员身份（/admin/me） | 无 loading | N/A | `catch {}`，角色留空 → 只读账号的写按钮会显示 | 吞错（注释称有意 fail-open；服务端仍鉴权） |
| AdminLayout | 登出 | 按钮 loading | N/A | `catch {}` 但 finally 清令牌并跳登录 | 好（有意） |

## 统计

- **伪装空**：16 处，**已全部修复**（t239 修 3：Battles/Users/Defenses；t242 修 13：ContentView×4、Economy×2、Levels×2、Defenses 挑战记录、Skills、Equipment、Recomputes、Wiki）。剩余 0。
- **吞错**：Dashboard 两个辅助聚合、Wiki 辅助聚合（均有意，注释已说明）；AdminLayout 身份 fail-open（有意，服务端仍鉴权）。
- **静默成功**：未发现（写操作失败都走 toast 错误文案）。
- **loading 残留**：未发现（所有 loader 都在 `finally` 里清）。

## 修复记录

### t239（3 处）

新增 `src/components/LoadErrorAlert.vue`（持久 `el-alert` + 重试按钮），三页各加 `loadError`：BattlesView、UsersView、DefensesView。
修复前：请求失败只弹 toast，`items` 保持 `[]`，页面照常渲染普通空态。
修复后：失败时顶部常驻「<区块>加载失败：<原因>」+「重试」；旧数据保留；重试成功即清除。

### t242（13 处）

复用 `LoadErrorAlert`，每页 `load()` 开头清空错误、catch 写入错误原文（保留原 toast）：
ContentView（公告/兑换码/审计/使用记录四个独立 ref）、EconomyView（商城与流水/订单）、LevelsView（关卡/波次）、DefensesView（挑战记录）、SkillsView、EquipmentView、RecomputesView、WikiView。

RED 断言原文（修复前，逐页）：

```
AssertionError: 失败时必须留下可读错误，而不是只剩空态: expected '公告与兑换码 …' to contain '公告列表加载失败'
AssertionError: 失败时必须留下可读错误，而不是只剩空态: expected '经济与商城 …' to contain '商城与流水加载失败'
AssertionError: 失败时必须留下可读错误，而不是只剩空态: expected '关卡配置 …' to contain '关卡列表加载失败'
AssertionError: 失败时必须留下可读错误，而不是只剩空态: expected '重算档位 …' to contain '重算台账加载失败'
AssertionError: 失败时必须留下可读错误，而不是只剩空态: expected '技能与合成配方 …' to contain '技能列表加载失败'
AssertionError: 失败时必须留下可读错误，而不是只剩空态: expected '装备 · 宝石 · 皮肤 …' to contain '装备目录加载失败'
AssertionError: 失败时必须留下可读错误，而不是只剩空页面: expected 'AI数据不足：/config 尚未加载 …' to contain '文档配置加载失败'
AssertionError: 失败时必须留下可读错误，而不是只剩空态: expected '防线值守 …' to contain '挑战记录加载失败'
```

GREEN：各页测试文件全过（Battles 36 / Users 56 / Defenses 23 / Content 63 / Economy 28 / Levels 38 / Recomputes 27 / Skills 22 / Equipment 9 / Wiki 28）。

## 未修项与理由

- **Dashboard 错误态缺「重试」**：已经有持久错误条（`loadError`），只差一个按钮；不在「伪装空」之列，留待下一轮。
- **Dashboard 反应伤害/战斗效率聚合、Wiki 实战分布/推荐**：辅助维度，失败后各自呈现「无记录」空态，注释写明有意不阻塞主内容。
- **AdminLayout 身份加载失败 fail-open**：注释说明是有意取舍（未知时按可写显示，服务端仍鉴权）；改动会影响只读账号的按钮可见性口径，需产品拍板。
- **RecomputesView 统计总账 / 档位**：失败时用 `ElMessage.warning` + 置 null，界面有区分（并非伪装成「0 条」），只是没有重试按钮。
