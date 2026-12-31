<script setup lang="ts">
import PageSkeleton from "@/components/PageSkeleton.vue"
import LoadErrorAlert from "@/components/LoadErrorAlert.vue"
import OffsetCapHint from "@/components/OffsetCapHint.vue"
import {onMounted, ref, computed, onActivated} from 'vue'
import { useRouter } from 'vue-router'
import { useAdminRole } from '@/utils/adminRole'
import { ElMessage, ElMessageBox } from 'element-plus'
import { csvDataRowCount, exportDateLabel, isCancel, fmtTime } from '@/utils/format'
import { cappedTotal } from '@/utils/offsetPager'
import { CURRENCY_LABEL } from '@/utils/currency'
import { ApiError } from '@/api/client'

import {
  fetchEconomy,
  fetchAdminOrders,
  updateShopItem,
  reorderShopItems,
  exportOrdersCsv,
  type AdminEconomyFlowView,
  type AdminOrderView,
  type AdminShopItemView,
} from '@/api'

/** 空态文案（2026-10-21 P5-8）：空表要说清「为什么空」。 */
const emptyText = '暂无流水记录'
const loading = ref(false)
// 三态（t242）：加载失败时保留旧数据，在表上方常驻错误条 + 重试；toast 仍作即时反馈。
const loadError = ref('')
const orderLoadError = ref('')
// 2026-10-21（P5-6 / 二轮审计 P2-3）：readonly 账号看不到写入口。
const { isReadonly } = useAdminRole()
const flows = ref<AdminEconomyFlowView[]>([])
const shop = ref<AdminShopItemView[]>([])
// t64：两次非原子 PUT 期间禁止再次排序，避免并发交错。
const shopSorting = ref(false)
// 订单列表（2026-10-31 实质优化第 33 轮）。
const orders = ref<AdminOrderView[]>([])
const orderTotal = ref(0)
const ORDER_PAGE_SIZE = 50
const orderPage = ref(1)
const orderFilterAnchor = ref<HTMLElement | null>(null)

/**
 * 订单筛选（2026-10-31 新一轮第 16 轮）：状态 + 创建日期范围。
 * date_to 传 YYYY-MM-DD 即可，服务端 queryTimeEnd 含结束当天，前端不再 +1。
 */
const orderStatus = ref('')

/** 订单状态中文映射：与玩家端 me.vue orderStatusText 权威口径一致。 */
function orderStatusText(s: string): string {
  const map: Record<string, string> = {
    pending: '待支付',
    paid: '已支付',
    delivered: '已发货',
    refunded: '已退款',
  }
  return map[s] ?? s
}

const orderDateRange = ref<[string, string] | null>(null)
// 渠道筛选（2026-11-01 新一轮第 67 轮）。
const orderProvider = ref('')

/**
 * 服务端可作价全集 = `walletColumns`（coin/gem/energy/keys）+ `walletTokens`
 * （道具币）。第 55 轮前只抄了前 4 个，`parsePriceMap` 因此把
 * `{"mastery_reset":5}` 这类服务端合法定价判成非法格式 —— 运营无法配置，
 * 而服务端 Buy 链路本身是支持的。守卫：`scripts/check-warnings.mjs` 的
 * `admin-config-drift` 会和服务端集合双向比对。
 */
const REASON_LABEL: Record<string, string> = {
  battle_loot: '战斗掉落',
  signin: '签到',
  task: '任务',
  shop: '商城消费',
  admin_grant: '后台发放',
  admin_revoke: '后台回收',
  defense_steal: '防线窃取',
  redeem: '兑换码',
}

/**
 * 通胀监控：净流入长期为正说明货币在贬值，需要回收。
 * 这直接对应 I-1 的反通胀设计 —— 数值堆叠不能替代正确搭配。
 *
 * ⚠️ 第 112 轮：服务端 AdminEconomy 的流水行字段是 `delta`/`count`
 * （SUM(delta)、COUNT(*)），**不是** `amount`/`cnt`，也没有 `updated_at`。
 * 修前读 `f.amount`（undefined→0），净流入 KPI 恒 0、显示「健康」，
 * 通胀监控形同虚设。这里改读真实字段。
 */
const netFlow = computed(() => {
  const out: Record<string, number> = {}
  for (const f of flows.value) {
    out[f.currency] = (out[f.currency] ?? 0) + f.delta
  }
  return out
})


/** R4 §1C.2：净流入 AI 洞察——基于当前流水的确定性结论，无数据则诚实空态。 */
const aiEconomyInsight = computed(() => {
  const entries = Object.entries(netFlow.value).filter(([, v]) => v !== 0)
  if (entries.length === 0) {
    return { empty: true, headline: '数据不足：暂无货币流水，无法判断回收压力', evidence: '净流入基于货币流水 delta 汇总；当前无可用记录。' }
  }
  const [cur, net] = entries.sort((a, b) => Math.abs(b[1]) - Math.abs(a[1]))[0]
  const label = CURRENCY_LABEL[cur] ?? cur
  if (net > 0) {
    return {
      empty: false,
      headline: label + '净流入 +' + net.toLocaleString() + '，回收压力上升，建议关注回收渠道',
      evidence: '当前页货币流水的 delta 汇总（总量列）；净流入为正意味着该货币在增发。',
    }
  }
  return {
    empty: false,
    headline: label + '净流入 ' + net.toLocaleString() + '，处于回收状态',
    evidence: '当前页货币流水的 delta 汇总（总量列）；净流入为负意味着货币在净回收。',
  }
})

/** AI 卡 CTA：readonly 只给结论不显写按钮，读操作切到订单筛选即可。 */
function focusOrderFilter() {
  orderFilterAnchor.value?.scrollIntoView({ behavior: 'smooth', block: 'center' })
}

function flowTone(net: number): 'success' | 'info' | 'warning' {
  if (net > 0) return 'warning'
  if (net === 0) return 'info'
  return 'success'
}

// 第 112 轮：商城行的 price 是 JSONB map（{coin:1000, gem:5}），不是数字；
// 服务端没有 currency 列，币种就在 price 的 key 上。
// 修前 `num(row, 'price')` 对一个 object 取 Number → NaN → 恒 0，
// `str(row, 'currency')` 恒空 —— 价格列全 0、货币列全空。
function priceMap(o: AdminShopItemView): Record<string, number> {
  return o.price ?? {}
}

function priceText(o: AdminShopItemView): string {
  const m = priceMap(o)
  const ks = Object.keys(m)
  if (ks.length === 0) return '—'
  return ks.map((k) => `${CURRENCY_LABEL[k] ?? k}:${m[k]}`).join('、')
}

/** 编辑框预填文本：与解析器同格式（原始货币键 + 半角逗号），只改金额即可被识别。 */
function priceEditText(o: AdminShopItemView): string {
  const m = priceMap(o)
  return Object.keys(m).map((k) => `${k}:${m[k]}`).join(', ')
}

function priceCurrencies(o: AdminShopItemView): string {
  const ks = Object.keys(priceMap(o))
  if (ks.length === 0) return '—'
  return ks.map((k) => CURRENCY_LABEL[k] ?? k).join('、')
}

/** enabled 是服务端布尔值（JSON true/false）。 */
function isOnSale(o: AdminShopItemView): boolean {
  return o.enabled === true
}

// 写后整页重拉与 keep-alive 返回刷新可重叠（侧栏在 v-loading 遮罩外）：
// 迟到的旧快照不得覆盖新数据，与 LevelsView/BattlesView 的 loadSeq 同款。
let loadSeq = 0
async function load(silent = false): Promise<boolean> {
  const seq = ++loadSeq
  loading.value = true
  loadError.value = ''
  try {
    const res = await fetchEconomy()
    if (seq !== loadSeq) return false
    flows.value = res.flows
    shop.value = res.shop
    return true
  } catch (e) {
    if (seq !== loadSeq) return false
    loadError.value = (e as Error).message
    if (!silent) ElMessage.error(`经济数据加载失败：${(e as Error).message}`)
    return false
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

/** 加载订单列表（2026-10-31 实质优化第 33 轮）。 */
let orderLoadSeq = 0
async function loadOrders() {
  const seq = ++orderLoadSeq
  orderLoadError.value = ''
  try {
    const res = await fetchAdminOrders(ORDER_PAGE_SIZE, (orderPage.value - 1) * ORDER_PAGE_SIZE, {
      // 状态 + 日期范围（2026-10-31 新一轮第 16 轮）
      status: orderStatus.value || undefined,
      date_from: orderDateRange.value?.[0] || undefined,
      date_to: orderDateRange.value?.[1] || undefined,
      // 渠道筛选（2026-11-01 新一轮第 67 轮）
      provider: orderProvider.value || undefined,
    })
    if (seq !== orderLoadSeq) return
    orders.value = res.items
    orderTotal.value = res.total ?? res.items.length
  } catch (e) {
    if (seq !== orderLoadSeq) return
    orderLoadError.value = (e as Error).message
    ElMessage.error(`订单加载失败：${(e as Error).message}`)
  }
}

/** 筛选条件变化时回到第一页并重新加载（2026-10-31 新一轮第 16 轮）。 */
function applyOrderFilter() {
  orderPage.value = 1
  loadOrders()
}

/**
 * 导出订单 CSV（2026-11-01 新一轮第 40 轮）。
 * 与列表同口径的状态 + 日期筛选；readonly 角色也可导出（读操作）。
 * 下载文件名带日期。
 */
async function onExportOrdersCsv() {
  try {
    const blob = await exportOrdersCsv({
      status: orderStatus.value || undefined,
      date_from: orderDateRange.value?.[0] || undefined,
      date_to: orderDateRange.value?.[1] || undefined,
      // 渠道筛选（2026-11-01 新一轮第 67 轮）：与列表同口径
      provider: orderProvider.value || undefined,
    })
    // 导出是全量筛选结果，条数必须来自实际 CSV，不能用当前页列表长度。
    const exportedCount = csvDataRowCount(await blob.text())
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `orders_${exportDateLabel()}.csv`
    document.body.appendChild(a)
    a.click()
    a.remove()
    URL.revokeObjectURL(url)
    ElMessage.success(`已导出 ${exportedCount} 条订单（当前筛选结果）`)
  } catch (e) {
    ElMessage.error(`导出失败：${(e as Error).message}`)
  }
}

const router = useRouter()

/**
 * 打开指定玩家的用户详情（2026-11-01 新一轮第 48 轮）。
 * 跳到用户管理页并携带 user_id，UsersView 挂载时会自动打开详情抽屉。
 */
function openUserDetail(userId: number) {
  router.push({ path: '/admin/users', query: { user_id: String(userId) } })
}

/**
 * 复制订单号（2026-11-01 新一轮第 89 轮）。
 * 运营对账/客服核查时把订单号贴到工单，无需手动选中。
 */
async function copyOrderNo(orderNo: string) {
  if (!orderNo) return
  try {
    await navigator.clipboard.writeText(orderNo)
    ElMessage.success('订单号已复制')
  } catch {
    ElMessage.error('复制失败，请手动选择复制')
  }
}

/**
 * 复制商城商品 ID（2026-11-01 新一轮第 97 轮）。
 * 运营把商品 id 贴到工单/排查时无需手动选中。
 */
async function copyShopId(id: number) {
  try {
    await navigator.clipboard.writeText(String(id))
    ElMessage.success(`已复制商品 ID ${id}`)
  } catch {
    ElMessage.error('复制失败，请手动选择复制')
  }
}

/**
 * 第 113 轮：价格输入「coin:100, gem:5」→ {coin:100, gem:5}。
 * 服务端 price 列是 JSONB 的 map[string]int（玩家 Buy 按 map 读），
 * 修前发裸数字 100 → 落库成 JSON 标量 → 该商品购买链路永久 500。
 * 货币 key 限定在 CURRENCY_LABEL（与服务端「货币全集」同一份名字）。
 */
function parsePriceMap(s: string): Record<string, number> | null {
  const out: Record<string, number> = {}
  const t = s.trim()
  if (t === '') return null
  for (const part of t.split(',')) {
    const p = part.trim()
    if (!p) continue
    const i = p.lastIndexOf(':')
    if (i <= 0) return null
    const k = p.slice(0, i).trim()
    // 先校验原始数量文本为非空十进制整数：空串 Number('') 会变成 0（免费），不能放过。
    const raw = p.slice(i + 1).trim()
    if (!/^\d+$/.test(raw)) return null
    const v = Number(raw)
    if (!Object.prototype.hasOwnProperty.call(CURRENCY_LABEL, k) || !Number.isSafeInteger(v)) return null
    out[k] = v
  }
  return Object.keys(out).length === 0 ? null : out
}

async function patchShop(row: AdminShopItemView, field: string, label: string) {
  // t250：写操作必须在函数级 fail-closed（与 t53/t246 同口径）——
  // 模板 v-if 只是隐藏按钮，不能作为唯一守卫。
  if (isReadonly.value) return
  try {
    // price 当前值显示成「金币:100、钻石:5」而不是 raw JSON；
    // 限购读的是 limit_per_day（服务端字段名，修前读 limit 恒空）
    const current = field === 'price' ? priceText(row) : String(row[field as keyof AdminShopItemView] ?? '')
    // 展示文本（中文货币名 + 顿号）只用于提示；输入框预填必须用解析器可识别的原始格式。
    const inputValue = field === 'price' ? priceEditText(row) : current
    const { value } = await ElMessageBox.prompt(
      `修改「${row.name}」的${label}（当前 ${current}${field === 'price' ? '，格式 货币:数量, 货币:数量' : ''}）`,
      '编辑商城项',
      { inputValue },
    )
    let parsed: unknown
    if (field === 'price') {
      parsed = parsePriceMap(value)
      if (parsed === null) {
        ElMessage.error('价格格式应为「货币:数量, 货币:数量」（如 coin:100, gem:5）')
        return
      }
    } else if (field === 'limit_per_day') {
      // 清空/纯空格不能 Number('') → 0（会被保存成不限购）；只接受显式十进制整数。
      const raw = String(value ?? '').trim()
      const n = Number(raw)
      if (!/^\d+$/.test(raw) || !Number.isSafeInteger(n)) {
        ElMessage.error('限购须为非负整数（0 = 不限）')
        return
      }
      parsed = n
    } else {
      parsed = value
    }
    await updateShopItem(row.id, { [field]: parsed })
    // 第 113 轮（A-7 同族）：写后读回不再 Object.assign 响应——
    // 服务端响应只有 {id, updated}，assign 完表格还是旧值却弹「已保存」。
    // 直接整页重拉：表格与 KPI 一起对齐真库。
    ElMessage.success('已保存')
    await load()
  } catch (e) {
    // 「取消」与「失败」分开（2026-10-21 二轮审计 P2-2）。
    if (isCancel(e)) return
    ElMessage.error(`保存失败：${(e as Error).message}`)
  }
}

/**
 * 商城商品上下移排序（2026-11-01 新一轮第 62 轮；t68/t80/t84 原子化）。
 * 表格一次展示全部分类，但 t68 服务的 reorder 只接受**同一分类**的 id 组；
 * 所以首尾判定和提交序列都必须按 category 子序列，而不是全局 shop 数组。
 */
function rowsOfCategory(category: string): AdminShopItemView[] {
  return shop.value.filter((s) => s.category === category)
}

function isFirstShopItem(row: AdminShopItemView): boolean {
  const rows = rowsOfCategory(row.category)
  return rows.length === 0 || rows[0].id === row.id
}

function isLastShopItem(row: AdminShopItemView): boolean {
  const rows = rowsOfCategory(row.category)
  return rows.length === 0 || rows[rows.length - 1].id === row.id
}

/** t80：把 ApiError.code 翻成运营能照着做的文案，不再一律显示原始英文。 */
function reorderErrorText(e: unknown): string {
  if (e instanceof ApiError) {
    switch (e.code) {
      case 'not_found': return '目标商品已不存在，请刷新列表后重试'
      case 'bad_input': return '排序参数无效，请刷新列表后重试'
      case 'bad_json': return '排序请求格式有误，请刷新列表后重试'
      default: break
    }
  }
  return (e as Error)?.message || '未知错误'
}

async function moveShopItem(row: AdminShopItemView, dir: -1 | 1): Promise<void> {
  if (isReadonly.value || shopSorting.value) return
  // t84：服务端只接受同分类 id 组；表格虽然混排，操作必须落在分类子序列内。
  const categoryRows = rowsOfCategory(row.category)
  const idx = categoryRows.findIndex((s) => s.id === row.id)
  if (idx < 0 || !categoryRows[idx + dir]) return
  // t68 契约：body 是新顺序的同分类 id 组（无重复），不是两条单条 PUT。
  const ids = categoryRows.map((s) => s.id)
  ;[ids[idx], ids[idx + dir]] = [ids[idx + dir], ids[idx]]
  shopSorting.value = true
  let wrote = false
  let writeError = ''
  let refreshed = false
  let refreshError = ''
  try {
    await reorderShopItems(ids)
    wrote = true
  } catch (e) {
    writeError = reorderErrorText(e)
    ElMessage.error(`排序失败：${writeError}`)
  } finally {
    // t47/t64：重拉完成前不报成功；t65：load 被抢占时不把「取消」当成未知错误。
    refreshed = await load(true)
    refreshError = loadError.value
    shopSorting.value = false
  }
  const refreshReason = refreshError || (refreshed ? '' : '并发刷新已取消')
  if (wrote) {
    if (refreshed) ElMessage.success('排序已更新')
    else ElMessage.warning(`排序请求已成功，但刷新最新列表失败：${refreshReason}；请点「重试」确认最终顺序`)
  } else if (!refreshed) {
    ElMessage.warning(`排序失败，且刷新最新列表失败：${writeError}；刷新失败原因：${refreshReason}；请重试确认当前顺序`)
  }
}
/**
 * P5-5：上架 / 下架。
 *
 * 服务端 `PUT /admin/shop/:id` 早就支持 `enabled`，但后台**没有入口** ——
 * 于是「临时下架一个出问题的商品」这件事运营根本做不到。
 *
 * 下架是破坏性动作（玩家会立刻买不到），所以要二次确认。
 */
async function toggleOnSale(row: AdminShopItemView) {
  if (isReadonly.value) return
  const next = !row.enabled
  try {
    await ElMessageBox.confirm(
      next
        ? `上架「${row.name}」？玩家将能立即购买。`
        : `下架「${row.name}」？玩家将立刻买不到它。`,
      next ? '上架商品' : '下架商品',
      { type: next ? 'info' : 'warning', confirmButtonText: next ? '上架' : '下架' },
    )
  } catch {
    return // 取消
  }
  try {
    await updateShopItem(row.id, { enabled: next })
    ElMessage.success(next ? '已上架' : '已下架')
    await load()
  } catch (e) {
    ElMessage.error(`操作失败：${(e as Error).message}`)
  }
}

/**
 * `el-table` 插槽给出的行类型是 element-plus 内部的 `DefaultRow`，
 * 它不能直接传给形参是 `AdminShopItemView` 的函数（TS2345），
 * 所以在调用点集中断言一次（编译后被擦除，运行时行为不变）。
 */
const asRow = (r: unknown) => r as AdminShopItemView

onMounted(() => {
  load()
  loadOrders()
})

/**
 * 2026-10-21（P5-9）：缓存视图重新可见时刷新数据。
 *
 * 布局用 `keep-alive`（max=4）缓存视图，而每个视图此前**只在
 * `onMounted` 加载一次** —— 于是「封禁一个用户 → 切到别的页 →
 * 切回来」看到的还是**旧数据**，运营会以为操作没生效。
 *
 * `onActivated` 是 keep-alive 视图重新可见时的钩子。
 */
/**
   * `onActivated` 在**首次挂载**时也会触发（vue 给 keep-alive 的子组件
   * 打标记并把钩子排进 post-render 队列），而 `onMounted` 已经加载过一次 ——
   * 两者都留着 = 每进一次页面发**两份**请求，还留下一个
   * 「后到的先渲染」的乱序窗口。
   *
   * 所以：首次的 `onActivated` 跳过，之后的才刷新。
   */
  let activatedOnce = false
onActivated(() => {
    if (!activatedOnce) {
    activatedOnce = true
    return
  }
load()
loadOrders()
})
</script>

<template>
  <div class="page">
    <PageSkeleton v-if="loading" />
    <div class="page-header">
      <div class="page-heading">
        <div class="page-title">经济与商城</div>
      <p class="page-subtitle">关注货币净流入与商城消耗，识别回收压力。</p>
      </div>
    </div>


    <section class="section-kicker" aria-label="经济监控概览">
      <span class="section-kicker-cn">经济监控概览</span>
      <span class="section-kicker-en">Economy Monitor</span>
    </section>
    <div class="ai-insight" role="status" aria-label="AI 运营洞察">
      <span class="ai-badge">AI</span>
      <div class="ai-insight-body">
        <div class="ai-insight-title">AI 回收压力诊断 · 规则引擎</div>
        <div class="ai-insight-headline">{{ aiEconomyInsight.headline }}</div>
        <div class="ai-insight-evidence">依据：{{ aiEconomyInsight.evidence }}</div>
      </div>
      <el-button v-if="!aiEconomyInsight.empty" class="ai-insight-cta" size="small" @click="focusOrderFilter">查看订单筛选</el-button>
    </div>
    <div class="kpi-strip">
      <div v-for="cur in Object.keys(CURRENCY_LABEL).slice(0, 4)" :key="cur" class="kpi-main">
        <div class="kpi-label">{{ CURRENCY_LABEL[cur] }}净流入</div>
        <div class="kpi-value">{{ (netFlow[cur] ?? 0) > 0 ? '+' : '' }}{{ netFlow[cur] ?? 0 }}</div>
        <el-tag :type="flowTone(netFlow[cur] ?? 0)" size="small">
          {{ netFlow[cur] && netFlow[cur]! > 0 ? '在贬值，考虑回收' : '健康' }}
        </el-tag>
      </div>
      <div class="kpi-sub-card"><div class="kpi-label">流水笔数</div><div class="kpi-value">{{ flows.length }}</div></div>
    </div>
    <div class="filter-bar">
      <span class="result-count" aria-live="polite" role="status">{{ flows.length }} 条流水 · {{ orders.length }} 笔订单</span>
    </div>

    <el-card shadow="never" header="货币流水" >
      <LoadErrorAlert :error="loadError" what="商城与流水" @retry="load" />
      <el-table :data="flows" size="small" stripe class="data-grid" style="font-variant-numeric: tabular-nums">
        <el-table-column label="货币" width="90">
          <template #default="{ row }">
            {{ CURRENCY_LABEL[row.currency] ?? row.currency }}
          </template>
        </el-table-column>
        <el-table-column label="来源" width="130">
          <template #default="{ row }">
            {{ REASON_LABEL[row.reason] ?? row.reason }}
          </template>
        </el-table-column>
        <el-table-column label="总量" width="120">
          <template #default="{ row }">{{ row.delta.toLocaleString() }}</template>
        </el-table-column>
        <el-table-column label="笔数" width="90">
          <template #default="{ row }">{{ row.count }}</template>
        </el-table-column>
        <el-table-column label="人均单笔" width="110">
          <template #default="{ row }">
            {{ row.count ? (row.delta / row.count).toFixed(1) : '—' }}
          </template>
        </el-table-column>
        <template #empty>
          <div class="empty-state" role="status">
            <div class="empty-state-glyph" aria-hidden="true">◇</div>
            <div class="empty-state-title">{{ emptyText }}</div>
            <p class="empty-state-reason">当前筛选条件下没有货币流水；净流入 KPI 与 AI 诊断同样基于该数据。</p>
            <el-button class="empty-state-action" size="small" @click="load()">刷新流水</el-button>
          </div>
        </template>
</el-table>
    </el-card>

    <!-- 订单明细（2026-10-31 实质优化第 33 轮） -->
    <el-card ref="orderFilterAnchor" shadow="never" header="支付订单" class="mt-2 order-filter-anchor">
      <div class="toolbar" style="margin-bottom: 8px">
        <!-- 订单筛选（2026-10-31 新一轮第 16 轮）：状态 + 日期范围 -->
        <el-select v-model="orderStatus" placeholder="全部状态" clearable style="width: 130px" @change="applyOrderFilter">
          <el-option label="待支付" value="pending" />
          <el-option label="已支付" value="paid" />
          <el-option label="已发货" value="delivered" />
          <el-option label="已退款" value="refunded" />
        </el-select>
        <!-- 渠道筛选（2026-11-01 新一轮第 67 轮） -->
        <el-select v-model="orderProvider" placeholder="全部渠道" clearable style="width: 130px; margin-left: 8px" @change="applyOrderFilter">
          <el-option label="mock" value="mock" />
          <el-option label="apple" value="apple" />
          <el-option label="wechat" value="wechat" />
          <el-option label="alipay" value="alipay" />
        </el-select>
        <el-date-picker
          v-model="orderDateRange"
          type="daterange"
          range-separator="至"
          start-placeholder="创建开始日期"
          end-placeholder="创建结束日期"
          value-format="YYYY-MM-DD"
          style="margin-left: 8px"
        />
        <el-button @click="applyOrderFilter">查询</el-button>
        <!-- 订单 CSV 导出（2026-11-01 新一轮第 40 轮） -->
        <el-button @click="onExportOrdersCsv">导出 CSV</el-button>
      </div>
      <LoadErrorAlert :error="orderLoadError" what="订单列表" @retry="loadOrders" />
      <el-table :data="orders" size="small" stripe>
        <el-table-column prop="id" label="ID" width="55" />
        <el-table-column label="订单号" min-width="180">
          <!-- 复制订单号（2026-11-01 新一轮第 89 轮）：对账贴工单 -->
          <template #default="{ row }">
            <span class="mono">{{ row.order_no }}</span>
            <el-button size="small" text type="primary" @click="copyOrderNo(row.order_no)">复制</el-button>
          </template>
        </el-table-column>
        <el-table-column label="玩家" min-width="110">
          <!-- 点击跳转用户详情（2026-11-01 新一轮第 48 轮）：
               运营在订单里发现异常支付时，需要直达该玩家详情核查。 -->
          <template #default="{ row }">
            <el-button link
              v-if="row.nickname"
              type="primary"
             
              @click="openUserDetail(row.user_id)"
            >
              {{ row.nickname }}
            </el-button>
            <span v-else class="muted">—</span>
          </template>
        </el-table-column>
        <el-table-column prop="sku" label="SKU" min-width="100" />
        <el-table-column label="金额" width="90">
          <template #default="{ row }">{{ (row.amount / 100).toFixed(2) }} 元</template>
        </el-table-column>
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <el-tag :type="row.status === 'paid' || row.status === 'delivered' ? 'success' : 'info'" size="small">
              {{ orderStatusText(row.status) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="provider" label="渠道" width="80" />
        <el-table-column label="创建时间" width="160">
          <template #default="{ row }">{{ fmtTime(row.created_at) }}</template>
        </el-table-column>
        <template #empty>
          <el-empty description="暂无订单" :image-size="60" />
        </template>
      </el-table>
      <el-pagination
        v-if="orderTotal > ORDER_PAGE_SIZE"
        v-model:current-page="orderPage"
        :page-size="ORDER_PAGE_SIZE"
        :total="cappedTotal(orderTotal, ORDER_PAGE_SIZE)"
        layout="prev, pager, next, total"
        size="small"
        background
        @current-change="loadOrders"
      />
      <OffsetCapHint :total="orderTotal" :page-size="ORDER_PAGE_SIZE" />
    </el-card>

    <el-card shadow="never" header="商城商品" class="mt-2">
      <el-table :data="shop" size="small" stripe>
        <el-table-column label="ID" width="100">
          <!-- 复制商品 ID（2026-11-01 新一轮第 97 轮）：运营工单/排查 -->
          <template #default="{ row }">
            <span>{{ row.id }}</span>
            <el-button size="small" text type="primary" @click="copyShopId(row.id)">复制</el-button>
          </template>
        </el-table-column>
        <el-table-column label="名称" min-width="140">
          <template #default="{ row }">{{ row.name }}</template>
        </el-table-column>
        <el-table-column prop="category" label="类目" width="90" />
        <el-table-column label="货币" width="80">
          <template #default="{ row }">{{ priceCurrencies(asRow(row)) }}</template>
        </el-table-column>
        <el-table-column label="价格" width="100">
          <template #default="{ row }">{{ priceText(asRow(row)) }}</template>
        </el-table-column>
        <el-table-column label="限购" width="90">
          <template #default="{ row }">
            {{ row.limit_per_day === 0 ? '不限' : row.limit_per_day }}
          </template>
        </el-table-column>
        <el-table-column label="上架" width="80">
          <template #default="{ row }">
            <el-tag :type="isOnSale(asRow(row)) ? 'success' : 'info'" size="small">
              {{ isOnSale(asRow(row)) ? '是' : '否' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="操作" width="230" fixed="right">
          <template #default="{ row }">
            <el-button v-if="!isReadonly" size="small" text @click="patchShop(asRow(row), 'price', '价格')">改价</el-button>
            <el-button v-if="!isReadonly" size="small" text @click="patchShop(asRow(row), 'limit_per_day', '限购次数')">
              限购
            </el-button>
            <el-button v-if="!isReadonly" size="small" text @click="patchShop(asRow(row), 'name', '名称')">改名</el-button>
            <el-button
              v-if="!isReadonly"
              size="small"
              text
              :type="isOnSale(asRow(row)) ? 'warning' : 'success'"
              @click="toggleOnSale(asRow(row))"
            >
              {{ isOnSale(asRow(row)) ? '下架' : '上架' }}
            </el-button>
            <!-- 排序（2026-11-01 新一轮第 62 轮）：与相邻商品交换 sort_order -->
            <el-button
              v-if="!isReadonly"
              size="small"
              text
              :disabled="shopSorting || isFirstShopItem(asRow(row))"
              @click="moveShopItem(asRow(row), -1)"
            >
              上移
            </el-button>
            <el-button
              v-if="!isReadonly"
              size="small"
              text
              :disabled="shopSorting || isLastShopItem(asRow(row))"
              @click="moveShopItem(asRow(row), 1)"
            >
              下移
            </el-button>
          </template>
        </el-table-column>
        <template #empty>
          <el-empty :description="emptyText" :image-size="60" />
        </template>
</el-table>
    </el-card>
  </div>
</template>
