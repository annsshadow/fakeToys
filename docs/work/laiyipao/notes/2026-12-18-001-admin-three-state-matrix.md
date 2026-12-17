# laiyipao admin 空/错/载三态矩阵（t239）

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
| BattlesView | 战报列表 | PageSkeleton | `#empty`「没有匹配的战报」+ 清空筛选 | **修复前：只有 toast**，表格照常显示空态；**修复后：LoadErrorAlert + 重试**，旧数据保留 | 已修（伪装空） |
| BattlesView | 详情抽屉 | 无 loading（打开即取） | N/A | toast，抽屉不打开 | 可接受 |
| BattlesView | 验真提交 | 按钮 loading | N/A | toast | 可接受 |
| UsersView | 用户列表 | PageSkeleton | `#empty`「没有匹配的用户」+ 清空筛选 | **修复前：只有 toast**；**修复后：LoadErrorAlert + 重试** | 已修（伪装空） |
| UsersView | 玩家详情抽屉 | `v-loading="detailLoading"`（finally 清） | 抽屉内各表 `#empty` | toast，抽屉内容 `detail=null` | 可接受（有 loading，无持久错误） |
| UsersView | 封禁/解封/发放/重置 | 无按钮 loading | N/A | toast 错误文案（不静默） | 可接受（无函数级 readonly 守卫另记） |
| DefensesView | 防线列表 | PageSkeleton | `#empty`「还没有人设置防线」+ 清空筛选 | **修复前：只有 toast**；**修复后：LoadErrorAlert + 重试** | 已修（伪装空） |
| DefensesView | 挑战记录对话框 | 无表格 loading | `#empty` | toast，列表保持旧值 | 伪装空（同类，本轮未修） |
| DefensesView | 删除防线 | N/A | N/A | toast 错误 + 末页页码回收 | 好 |
| ContentView | 公告表 | PageSkeleton（loadAll） | `#empty`「暂无记录」+ 刷新公告 | 每个 loader 各自 toast，无持久错误态；失败后表仍是空态 | 伪装空（同类，本轮未修） |
| ContentView | 兑换码表 | 同上 | `#empty` + 刷新 | 同上 | 伪装空（未修） |
| ContentView | 审计日志表 | 同上 | `#empty` + 刷新 | 同上 | 伪装空（未修） |
| ContentView | 使用记录对话框 | 无表格 loading | `el-empty` 暂无使用记录 | toast | 伪装空（未修） |
| ContentView | 公告/兑换码写操作 | 按钮 loading | N/A | toast 错误（不静默） | 好 |
| EconomyView | 商城/流水 | PageSkeleton | `#empty` | toast，列表保持空 | 伪装空（未修） |
| EconomyView | 支付订单 | 无表格 loading | `el-empty` 暂无订单 | toast | 伪装空（未修） |
| EconomyView | 改价/限购/排序/上下架 | 无按钮 loading | N/A | toast；成功均 `load()` | 好（无函数级 readonly 守卫另记） |
| LevelsView | 关卡列表 | PageSkeleton | `#empty` + 清空筛选 | toast，列表保持空 | 伪装空（未修） |
| LevelsView | 波次抽屉 | `waveLoading` → `el-empty`「加载中…」 | `el-empty` 空态文案 | toast；`waveRows=[]` → 显示普通空态；finally 清 loading | 伪装空（未修，loading 无残留） |
| LevelsView | 启停/编辑/重建/重生成 | 保存按钮 loading | N/A | toast | 好（无函数级 readonly 守卫另记） |
| SkillsView | 技能表 | PageSkeleton | `#empty`「技能表为空」 | toast，列表保持空 | 伪装空（未修） |
| EquipmentView | 装备/宝石/皮肤 | PageSkeleton | 三个 tab 各有 `#empty` | toast，列表保持空 | 伪装空（未修） |
| RecomputesView | 重算台账 | PageSkeleton | `#empty` | toast，列表保持空 | 伪装空（未修） |
| RecomputesView | 统计总账 | `statsLoading` | summary=null 时文案 | `ElMessage.warning` + summary=null | 可接受（有区分，无重试） |
| RecomputesView | 重算档位 | 按钮 loading | N/A | `ElMessage.warning` + modeState=null | 可接受 |
| WikiView | 文档配置（/config） | `v-loading`（finally 清） | N/A | toast；`cfg` 保持 null，各章节按 `cfg?.` 渲染为空 | 吞错/半伪装空（未修） |
| WikiView | 实战分布 / 推荐（辅助） | 无独立 loading | 空数组 | `catch { [] }` / `{ null }` | 吞错（辅助，有意，注释已说明） |
| LoginView | 登录表单 | 按钮 loading | N/A | 内联 `el-alert` + 错误文案 | 好（标准错误态） |
| AdminLayout | 管理员身份（/admin/me） | 无 loading | N/A | `catch {}`，角色留空 → 只读账号的写按钮会显示 | 吞错（注释称有意 fail-open；服务端仍鉴权） |
| AdminLayout | 登出 | 按钮 loading | N/A | `catch {}` 但 finally 清令牌并跳登录 | 好（有意） |

## 统计

- **伪装空**（失败后仍显示普通空态）：Battles、Users、Defenses（本轮已修）；Content×4、Economy×2、Levels×2、Skills、Equipment、Recomputes、Wiki 共 13 处同类。
- **吞错**：Dashboard 两个辅助聚合、Wiki 辅助聚合（均有意）；Wiki 主配置、AdminLayout 身份（风险）。
- **静默成功**：未发现（写操作失败都走 toast 错误文案）。
- **loading 残留**：未发现（所有 loader 都在 `finally` 里清；详情/保存/统计各自有清理）。

## 本轮修复（3 处，均为「伪装空」）

统一形态：新增 `src/components/LoadErrorAlert.vue`（持久 `el-alert` + 重试按钮），三页各加 `loadError` ref：

1. `BattlesView` 战报列表
2. `UsersView` 用户列表
3. `DefensesView` 防线列表

修复前：请求失败只弹 toast，`items` 保持 `[]`，页面照常渲染「没有匹配的战报 / 没有匹配的用户 / 还没有人设置防线」空态。
修复后：失败时顶部常驻「<区块>加载失败：<原因>」+「重试」按钮；旧数据保留不清空；重试重新请求，成功即清除错误条。

RED 断言（修复前原文）：

```
AssertionError: 失败时必须明确说「加载失败」，不能只剩「没有匹配的战报」: expected '战斗记录与验真 …' to contain '战报列表加载失败'
AssertionError: 失败时必须明确说「加载失败」，不能只剩「没有防线」: expected '防线值守 …' to contain '防线列表加载失败'
AssertionError: 失败时必须明确说「加载失败」，不能只剩「没有用户」: expected '用户管理 …' to contain '用户列表加载失败'
```

## 未修项与理由

- ContentView / EconomyView / LevelsView / SkillsView / EquipmentView / RecomputesView 的同类「伪装空」：同一修法可复制，但本轮验收只要求 ≥3 处；逐个加会扩大改动面，留待后续任务（矩阵已列全）。
- Dashboard 错误态缺「重试」：已有持久错误条，补按钮是小改动，但不在「伪装空/吞错」优先项内。
- WikiView 主配置失败：文档站是公开页，失败后整页近乎空白；建议下一轮加错误态。
- AdminLayout 身份加载失败 fail-open：有注释说明是有意取舍，且服务端仍鉴权；未改。
