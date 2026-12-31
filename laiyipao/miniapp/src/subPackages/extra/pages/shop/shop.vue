<template>
  <!-- 2026-11-16：之前根节点是全项目未定义的 `.page`，也没有 `.pad` / `.safe-bottom`
       —— 商城成了唯一左右贴边、底部压 Home indicator 的页面。 -->
  <view class="page-root">
    <view class="pad safe-bottom">
      <view class="wallet-bar">
        <view class="res-pill">
          <Icon name="gemcurrency" :size="26" />
          <text class="mono">{{ walletKnown ? wallet.gem : '—' }}</text>
        </view>
        <view class="res-pill">
          <Icon name="coin" :size="26" />
          <text class="mono">{{ walletKnown ? wallet.coin : '—' }}</text>
        </view>
        <view class="res-pill">
          <Icon name="bolt" :size="26" />
          <text class="mono">{{ walletKnown ? wallet.energy : '—' }}</text>
        </view>
        <!-- 钥匙只读展示：三星通关等途径会发，当前版本暂无消耗入口，商城也不再售卖。 -->
        <view class="res-pill">
          <text class="res-glyph">🔑</text>
          <text class="mono">{{ walletKnown ? wallet.keys : '—' }}</text>
        </view>
      </view>
      <view v-if="walletError" class="wallet-error" role="alert">
        <text class="wallet-error-text">钱包余额加载失败：{{ walletError }}</text>
        <text
          class="wallet-retry"
          role="button"
          tabindex="0"
          @click="retryWallet"
          @keydown.enter="retryWallet"
          @keydown.space.prevent="retryWallet"
        >{{ walletRetrying ? '重试中…' : '重试 →' }}</text>
      </view>

      <view class="section-kicker section-kicker--ai r3-enter">
        <text class="section-kicker-cn">商城决策台</text>
        <text class="section-kicker-en">SHOP INTELLIGENCE</text>
      </view>
      <view class="r3-kpi r3-enter polish-surface polish-lift polish-rise">
        <view class="r3-kpi-main">
          <text class="r3-kpi-num">{{ r3AiShop ? r3AiShop.name : '暂无推荐' }}</text>
          <text class="r3-kpi-label">今日补给建议</text>
          <text class="r3-kpi-sub">{{ r3AiShop ? r3AiShop.reason : loading ? '正在读取商品' : '暂无可推荐的补给' }}</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ items.length }}</text>
          <text class="r3-kpi-label">在售商品</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ clearCost.length }}</text>
          <text class="r3-kpi-label">限购币种</text>
        </view>
      </view>
      <view class="r3-filter" aria-label="商品分类筛选">
        <text class="r3-chip" :class="{ active: r3Group === '' }" role="button" tabindex="0" :aria-pressed="r3Group === ''" @click="r3Group = ''" @keydown.enter="r3Group = ''">全部 {{ items.length }}</text>
        <text v-for="g in groups" :key="'f' + g.key" class="r3-chip" :class="{ active: r3Group === g.key }" role="button" tabindex="0" :aria-pressed="r3Group === g.key" @click="r3Group = g.key" @keydown.enter="r3Group = g.key">
          {{ g.label }} {{ g.items.length }}
        </text>
      </view>
      <view v-if="r3AiShop" class="r3-ai r3-enter polish-surface polish-rise">
        <view class="r3-ai-head">
          <text class="r3-ai-badge">AI</text>
          <text class="r3-ai-title">AI 建议 · 可购买的补给</text>
          <text class="r3-ai-engine">规则引擎</text>
        </view>
        <text class="r3-ai-conclusion">{{ r3AiShop.conclusion }}</text>
        <text class="r3-ai-basis">依据：{{ r3AiShop.basis }}</text>
        <text class="r3-ai-cta" role="button" @click="r3FocusShopItem(r3AiShop.id)" tabindex="0" @keydown.enter="r3FocusShopItem(r3AiShop.id)">定位到该商品 →</text>
      </view>

      <view v-if="!loading && items.length" class="link shop-details" role="button" tabindex="0" :aria-expanded="detailsOpen" @click="detailsOpen = !detailsOpen" @keydown.enter="detailsOpen = !detailsOpen" @keydown.space.prevent="detailsOpen = !detailsOpen">{{ detailsOpen ? '收起补给统计 ▴' : '查看今日余量、限购成本与比价 ▾' }}</view>
      <view v-show="detailsOpen">
      <view v-if="!loading && todaySupply.length" class="card supply-card">
        <view class="card-title">今日还可获取</view>
        <view class="supply-chips">
          <text v-for="s in todaySupply" :key="s.key" class="supply-chip">{{ s.label }} {{ s.unlimited ? '不限' : '×' + s.count }}</text>
        </view>
      </view>

      <!-- G113 今日限购清空成本 -->
      <view v-if="!loading && clearCost.length" class="card">
        <view class="card-title">买空今日限购需</view>
        <view class="clear-cost-row">
          <text v-for="c in clearCost" :key="c.key" class="clear-cost-chip">
            {{ c.label }} {{ c.cost }}<text v-if="walletKnown && c.gap > 0" class="cc-gap">（差 {{ c.gap }}）</text>
            <text v-else-if="walletKnown" class="cc-ok">（够）</text>
            <text v-else class="dim">（余额未知）</text>
          </text>
        </view>
      </view>

      <!-- G126 性价比对照 -->
      <view v-if="!loading && valueTable.length" class="card">
        <view class="card-title">性价比对照<text class="dim">仅比较同币种、同产出</text></view>
        <view v-for="vg in valueTable" :key="vg.currency" class="value-group">
          <text class="dim">{{ vg.currency }} · 每单位花费</text>
          <view v-for="(r, i) in vg.rows" :key="i" class="value-row">
            <text>{{ i + 1 }}. {{ r.name }}</text>
            <text class="mono">{{ r.per }}</text>
          </view>
        </view>
      </view>
      </view>

      <view class="r3-data-grid">
      <view v-for="g in r3Groups" :key="g.key" class="card">
        <text class="card-title">{{ g.label }}<text class="group-count">{{ g.items.length }} 件</text></text>
        <view
          v-for="it in g.items"
          :key="it.id"
          :id="'shop-' + it.id"
          class="shop-row list-row polish-press"
          :class="{ 'bought-flash': justBoughtId === it.id, 'buy-failed': justFailedId === it.id }"
        >
          <view class="icon-badge">
            <Icon :name="it.category === 'gem' ? 'gem' : it.category === 'boost' ? 'bolt' : 'bag'" :size="40" />
          </view>
          <view class="flex-1">
            <text class="skill-name">{{ it.name }}</text>
            <!-- R59 价格是「值不值」判断的核心，加「花费」标签并加重 -->
            <text class="price-text block">花费 {{ priceText(it) }}</text>
            <!-- 每日限购进度（2026-11-01 新一轮第 49 轮；2026-11-17 R17 改进度条）：
                 纯文字「今日已购 x/y」看不出还剩多少，做成 mini 条 + 文案。 -->
            <view v-if="it.limit_per_day > 0" class="limit-wrap">
              <view class="limit-bar">
                <view
                  class="limit-fill"
                  :style="{ width: limitPct(it) + '%' }"
                  :class="{ full: soldOut(it), 'ok-pulse': soldOut(it) }"
                />
              </view>
              <text class="dim limit-text">{{ purchaseProgressText(it) }}</text>
            </view>
          </view>
          <view class="skill-act">
            <view v-if="buyingId === it.id" class="row" style="gap: 6rpx; align-items: center">
              <view class="spinner" />
              <text class="dim">购买中…</text>
            </view>
            <text
              v-else
              class="link"
              :class="{ 'link-off': soldOut(it), 'link-cant-afford': walletKnown && !soldOut(it) && !canAfford(it) }"
              role="button"
              tabindex="0"
              :aria-disabled="soldOut(it) || (walletKnown && !canAfford(it)) ? 'true' : 'false'"
              :aria-label="soldOut(it) ? `${it.name} 已售罄` : `购买 ${it.name}（${affordHint(it)}）`"
              @click="doBuy(it)"
              @keydown.enter="doBuy(it, $event)"
              @keydown.space.prevent="doBuy(it, $event)"
            >{{ soldOut(it) ? '已售罄' : walletKnown && !canAfford(it) ? '余额不足' : '购买' }}</text>
          </view>
        </view>
        <text v-if="soldOutGroup(g)" class="dim shop-sold-out">本组今日已买满，明天再来</text>
      </view>
      </view>

      <view v-if="loading" class="card" role="status" aria-busy="true" aria-label="数据加载中">
        <text class="muted">加载中…</text>
        <view v-for="n in 3" :key="n" class="skeleton-row">
          <view class="skeleton-bar" style="width: 64rpx; height: 64rpx; border-radius: 12rpx" />
          <view class="skeleton-bar" style="width: 42%" />
          <view class="skeleton-bar" style="width: 12%; margin-left: auto" />
        </view>
      </view>
      <LoadErrorCard v-else-if="loadError" title="商城加载失败" :message="loadError" @retry="load" />
      <view v-else-if="items.length === 0" class="card empty-block">
        <view class="r3-empty" aria-live="polite" role="status">
          <view class="r3-empty-slot empty-glyph">AI</view>
          <text class="r3-empty-title">商城还没有可售商品</text>
          <text class="r3-empty-reason">服务端商品表为空或尚未下发，暂时没有价格可比较。运营上新后会自动出现，稍后再来看看。</text>
          <text class="r3-empty-action" role="button" @click="load()" tabindex="0" @keydown.enter="load()">重新加载商城</text>
        </view>
      </view>
    </view>
  </view>
</template>

<script setup lang="ts">
/**
 * 商城页。
 *
 * # 为什么这个页面是「C 口径闭环」的一部分，而不是新功能
 *
 * 三种道具（`revive_token` / `mastery_reset` / `gem_wash_token`）
 * **唯一的发放途径就是商城** —— 签到、任务、成就、兑换码都不发它们。
 *
 * 而在补上这个页面之前，客户端里 `fetchShop` / `buyItem` 两个函数
 * 没有任何页面调用方：服务端的消费端点全都在，玩家却拿不到道具。
 *
 * 「服务端有扣减逻辑」不等于「玩家能用」—— 前者是代码完成度，
 * 后者才是机制闭环。这个页面补的是后者。
 */
import { onMounted, ref, computed, nextTick } from 'vue'
import { onShow } from '@dcloudio/uni-app'
import * as api from '@/api/client'
import { useGameStore } from '@/store/game'
import Icon from '@/components/Icon.vue'
import LoadErrorCard from '@/components/LoadErrorCard.vue'
import { currencyName, payloadName } from '@/utils/labels'

const store = useGameStore()
const items = ref<ShopItem[]>([])
const loading = ref(true)
const detailsOpen = ref(false)
/**
 * 请求错误原因；空串表示「确实加载成功了」。
 *
 * 为什么要单独一个字段而不是靠 `items.length === 0` 区分：
 * 「拉不到」与「商城真的空」在界面上都长成空白，而后者会让玩家
 * 以为自己错过了什么，前者会让玩家以为是游戏坏了 —— 只有 toast
 * 知道真相，3 秒后就没了。所以错误必须留在页面上。
 */
const loadError = ref('')
/** 正在购买的商品 id；非 0 时禁用全部购买按钮，防连点连扣。 */
const buyingId = ref(0)
/** R35 购买成功行高亮（1.2s 后自动熄灭）。 */
const justBoughtId = ref(0)
/** R84 购买失败行红闪。 */
const justFailedId = ref(0)
let boughtTimer: ReturnType<typeof setTimeout> | null = null
let failedTimer: ReturnType<typeof setTimeout> | null = null
const wallet = ref<{ coin: number; gem: number; energy: number; keys: number; tokens?: Record<string, number> }>({ coin: 0, gem: 0, energy: 0, keys: 0, tokens: {} })
/** #672：统一读取可用余额——普通货币读顶层字段，道具读 wallet.tokens。 */
function availableAmount(kind: string): number {
  const w = wallet.value as unknown as Record<string, unknown>
  const direct = w[kind]
  if (typeof direct === 'number' && Number.isFinite(direct)) return direct
  const tokens = w.tokens
  if (tokens && typeof tokens === 'object') {
    const v = (tokens as Record<string, unknown>)[kind]
    if (typeof v === 'number' && Number.isFinite(v)) return v
  }
  return 0
}
/** t504-3：load 请求序号，只有最后一次发起的 load 能写页面状态。 */
let loadSeq = 0
/** t520：钱包写入序号。load 与 retryWallet 都会拉钱包，只有最后发起的那个能写。 */
let walletSeq = 0
/** 钱包余额拉取失败原因；非空时钱包条下方显示提示与重试（t975）。 */
const walletError = ref('')
/** 钱包单独重试的在途态，防连点。 */
const walletRetrying = ref(false)

/** 只重拉钱包（不重拉商品），成功后同步全局钱包并清掉失败提示。 */
async function retryWallet(): Promise<void> {
  if (walletRetrying.value) return
  walletRetrying.value = true
  const seq = ++walletSeq
  try {
    const w = await api.fetchWallet()
    // t520：期间若有更新的 load / 重试发起，这份旧响应直接丢弃。
    if (seq !== walletSeq) return
    wallet.value = w
    store.wallet = { ...store.wallet, ...wallet.value }
    walletError.value = ''
  } catch (e) {
    if (seq !== walletSeq) return
    walletError.value = (e as Error)?.message || '请稍后重试'
  } finally {
    walletRetrying.value = false
  }
}

/* -------------------------------------------------------------------------- */
/* G82 今日产出总览（第七批）                                                   */
/* 聚合「今天还能买」的商品，按产出类型统计剩余次数 —— 玩家一眼看到今天还能补什么。 */
/* 不臆造货币汇率，只统计次数与产出类型。数据来自 items。                         */
/* -------------------------------------------------------------------------- */
/** G126 性价比对照：同货币分组内按「每单位货币产出量」排序，不臆造跨货币汇率。 */
const valueTable = computed(() => {
  const groups = new Map<string, Array<{ name: string; per: number }>>()
  for (const it of items.value) {
    if (soldOut(it)) continue
    const priceEntries = Object.entries(it.price).filter(([, v]) => v > 0)
    if (priceEntries.length !== 1) continue // 多货币混合商品不做折算，避免误导
    const [cur, amount] = priceEntries[0]!
    const gains = Object.entries(it.payload).filter(([, count]) => count > 0)
    if (gains.length !== 1) continue
    const [kind, count] = gains[0]!
    const key = `${currencyName(cur)} → ${gainLabel(kind, it)}`
    const rows = groups.get(key) ?? []
    rows.push({ name: it.name, per: amount / count })
    groups.set(key, rows)
  }
  return [...groups].filter(([, list]) => list.length > 1).map(([currency, list]) => ({
    currency,
    rows: list.sort((a, b) => a.per - b.per).map((row) => ({ ...row, per: Number(row.per.toPrecision(4)) })),
  }))
})

/** G113 今日限购清空成本：按货币汇总「买空今日限购」总花费与余额缺口。 */
const clearCost = computed(() => {
  const need: Record<string, number> = {}
  for (const it of items.value) {
    const left = it.limit_per_day > 0 ? it.limit_per_day - it.bought_today : 0
    if (left <= 0) continue
    for (const [k, v] of Object.entries(it.price)) {
      if (v <= 0) continue
      need[k] = (need[k] ?? 0) + v * left
    }
  }
  return Object.entries(need).map(([k, cost]) => ({
    key: k,
    label: currencyName(k),
    cost,
    have: availableAmount(k),
    gap: Math.max(0, cost - availableAmount(k)),
  }))
})

/** 钱包是否拉取成功；失败时余额条显示 0，不能据此判断「差多少 / 够不够」。 */
const walletKnown = computed(() => !loading.value && !walletError.value)

function gainLabel(kind: string, item: ShopItem) {
  if (kind.startsWith('equipment_')) return item.name
  return kind === 'gem_instance' ? '随机宝石' : payloadName(kind)
}

const todaySupply = computed(() => {
  const m = new Map<string, { key: string; label: string; count: number; unlimited: boolean }>()
  for (const it of items.value) {
    const unlimited = it.limit_per_day <= 0
    const left = unlimited ? 1 : it.limit_per_day - it.bought_today
    if (!unlimited && left <= 0) continue
    for (const [k, count] of Object.entries(it.payload)) {
      if (count <= 0) continue
      const cur = m.get(k) ?? { key: k, label: gainLabel(k, it), count: 0, unlimited: false }
      cur.count += left * count
      cur.unlimited = cur.unlimited || unlimited
      m.set(k, cur)
    }
  }
  return [...m.values()]
})

/** 与服务端 `economy.ShopItemView` 一一对应。 */
interface ShopItem {
  id: number
  code: string
  name: string
  category: string
  /** 花费：`{coin: n}` / `{gem: n}` / `{energy: n}`，全 0 表示免费。 */
  price: Record<string, number>
  /** 产出：`{coin: n}` / `{token: n}` / `{gem_instance: 1}`。 */
  payload: Record<string, number>
  /** 每日限购；0 = 不限次。 */
  limit_per_day: number
  bought_today: number
}

/** 类目分组。顺序即展示顺序。 */
const CATEGORY_ORDER = [
  { key: 'currency', label: '货币补给' },
  { key: 'gem', label: '宝石' },
  { key: 'boost', label: '强化道具' },
  { key: 'starter', label: '新手礼包' },
  { key: 'equipment', label: '装备' },
  { key: 'other', label: '其他' },
] as const

/** 服务端 ShopItemView.category 的已知取值；未知类目一律归到「其他」，不再静默丢弃。 */
const KNOWN_CATEGORY_KEYS = new Set<string>(CATEGORY_ORDER.map((c) => c.key))

const groups = ref<{ key: string; label: string; items: ShopItem[] }[]>([])

/** 第六批 R58：确认弹窗里预判余额是否足够，不必点了才报错。 */
function canAfford(it: ShopItem): boolean {
  return Object.entries(it.price).every(([k, v]) => v <= 0 || availableAmount(k) >= v)
}

function affordHint(it: ShopItem): string {
  if (!walletKnown.value) return '余额未知，以实际支付结果为准'
  for (const [k, v] of Object.entries(it.price)) {
    if (v <= 0) continue
    const have = availableAmount(k)
    if (have < v) return `余额不足：还差 ${v - have} ${currencyName(k)}`
  }
  return '余额充足'
}

function priceText(it: ShopItem): string {
  const parts = Object.entries(it.price)
    .filter(([, v]) => v > 0)
    .map(([k, v]) => `${v} ${currencyName(k)}`)
  const pay = parts.length ? parts.join(' + ') : '免费'
  const gain = Object.entries(it.payload)
    .filter(([, count]) => count > 0)
    .map(([k, v]) => (k === 'gem_instance' && v === 1 ? payloadName(k) : `${v} ${gainLabel(k, it)}`))
    .join(' + ')
  return gain ? `${pay} → ${gain}` : pay
}

/** 今日已买满（`limit_per_day` 为 0 表示不限次）。 */
function soldOut(it: ShopItem): boolean {
  return it.limit_per_day > 0 && it.bought_today >= it.limit_per_day
}

/**
 * 每日限购进度文案（2026-11-01 新一轮第 49 轮）。
 *
 * 此前只有「今日已买满」/「购买」两种状态 —— 玩家看不到还剩几次
 * 购买机会，限购商品只能靠试错。有限购时显示「今日已购 x/y」，
 * 买满显示「今日已买满」；不限购（limit_per_day=0）不显示。
 */
function purchaseProgressText(it: ShopItem): string {
  if (it.limit_per_day <= 0) return ''
  if (it.bought_today >= it.limit_per_day) return '今日已买满'
  return `今日已购 ${it.bought_today}/${it.limit_per_day}`
}

/** 限购进度百分比（100 轮打磨 R17）：mini 条宽度。 */
function limitPct(it: ShopItem): number {
  if (it.limit_per_day <= 0) return 0
  return Math.min(100, Math.round((it.bought_today / it.limit_per_day) * 100))
}

async function load() {
  // t504-3：load 可并发（首次进入、购买成功后重拉、失败后重拉），
  // 没有序号时先发的旧响应后到，会把新钱包/商品覆盖回旧值。
  // 只让最后一次发起的 load 写状态。
  const seq = ++loadSeq
  const wseq = ++walletSeq
  loading.value = true
  loadError.value = ''
  // 钱包与商品**真正并发**（2026-10-31 实质优化第 30 轮）：
  // 此前的注释写着「并发」，实现却是先等商品再等钱包 ——
  // 两件事互不依赖，串起来会让首屏白等一倍时间。
  // 各自的错误独立处理：商品失败显示错误但不影响钱包；
  // 钱包失败静默（价格已写在每行里，不影响下单判断）。
  const [shopResult, walletResult] = await Promise.all([
    api.fetchShop().then(
      (r): { items: ShopItem[]; error: string } => ({
        items: Array.isArray(r) ? r : (r?.items ?? []),
        error: '',
      }),
      (e: Error): { items: ShopItem[]; error: string } => ({
        items: [],
        error: e.message,
      }),
    ),
    api.fetchWallet().then(
      (w): { wallet: typeof wallet.value; ok: boolean; error: string } => {
        return { wallet: w, ok: true, error: '' }
      },
      (e: Error): { wallet: typeof wallet.value; ok: boolean; error: string } => {
        // t975：钱包失败不能静默 —— 余额条会显示 0，与真的没币不可分。
        return {
          wallet: { coin: 0, gem: 0, energy: 0, keys: 0, tokens: {} },
          ok: false,
          error: e?.message || '请稍后重试',
        }
      },
    ),
  ])

  // 已被更新的 load 取代：旧响应不得写商品、钱包、错误或 loading。
  if (seq !== loadSeq) return

  items.value = shopResult.items
  loadError.value = shopResult.error
  if (shopResult.error) {
    // 拉不到商城 ≠ 商城是空的；后者会误导玩家去别处找。
    uni.showToast({ title: shopResult.error, icon: 'none' })
  }
  // t520：钱包写入也受 walletSeq 约束（retryWallet 可能在本 load 之后发起）。
  if (wseq === walletSeq) {
    if (walletResult.ok) {
      walletError.value = ''
      wallet.value = walletResult.wallet
      // 全局钱包也必须以服务端为准：商城是洗练石/续战令/专精重置券的唯一发放途径，
      // 不同步的话从商城 navigateBack 回背包（无 onShow）后，doWash 读的
      // store.wallet.tokens.gem_wash_token 仍是旧值 —— 买了券却被提示「没有洗练券」。
      store.wallet = { ...store.wallet, ...wallet.value }
    } else {
      walletError.value = walletResult.error
    }
  }
  groups.value = CATEGORY_ORDER.map((c) => ({
    key: c.key,
    label: c.label,
    items: items.value.filter((x) => {
      const key = x.category || ''
      return (KNOWN_CATEGORY_KEYS.has(key) ? key : 'other') === c.key
    }),
  })).filter((g) => g.items.length > 0)
  if (!groups.value.some((group) => group.key === r3Group.value)) r3Group.value = ''
  loading.value = false
}

/**
 * t393：吞掉「打开确认框的那次按键」的 keyup。
 *
 * 键盘在购买链接上按 Enter/Space：keydown 同步打开确认框，随后链接被「购买中…」
 * 加载态替换、焦点落到 body，同一次按键的 keyup 会冒泡到弹层的全局确认上，
 * 等于「一按就买」。只吞紧随其后的同一个键的 keyup（下一次 keyup 必属同一次按键），
 * 用户之后再按 Enter 仍能正常确认。弹层关闭时也要清理，避免残留监听吞掉后续按键。
 */
let swallowKeyupCleanup: (() => void) | null = null
/** t393：浏览器与测试工具对键名的写法不一致（'Enter'/'enter'、' '/'Spacebar'），归一后比较。 */
function normalizeKey(k: string): string {
  const s = (k || '').toLowerCase()
  return s === 'spacebar' || s === 'space' ? ' ' : s
}
function swallowNextKeyup(key: string): void {
  if (typeof document === 'undefined') return
  swallowKeyupCleanup?.()
  const wanted = normalizeKey(key)
  const onKeyup = (e: KeyboardEvent) => {
    if (normalizeKey(e.key) !== wanted) return
    e.stopPropagation()
    cleanup()
  }
  const cleanup = () => {
    document.removeEventListener('keyup', onKeyup, true)
    if (swallowKeyupCleanup === cleanup) swallowKeyupCleanup = null
  }
  document.addEventListener('keyup', onKeyup, true)
  swallowKeyupCleanup = cleanup
}

async function doBuy(it: ShopItem, keyEvent?: Event) {
  if (buyingId.value !== 0) return
  if (soldOut(it)) return
  // ⚠️ 守卫必须在 showModal **之前**置位（同 battle.vue 放弃局的做法）：
  // 弹窗 await 期间 buyingId 若还是 0，连点第二件会穿过守卫弹出第二个确认框，
  // 两个都确认就发两次 buyItem —— 每次调用生成不同幂等键（client.ts），
  // 服务端按两笔成交，玩家被扣两次币。取消时也必须复位，否则按钮卡在「购买中」。
  buyingId.value = it.id
  // 购买二次确认（2026-11-01 新一轮第 91 轮）：消耗货币，防止误点误购。
  // t432：两次确认。平台弹层默认把 Enter 映射到确认按钮，单次确认等于「打开即成交」
  // （t393 只能吞掉打开弹层的那一次 keyup）。第一次确认只推进到「确认支付」，第二次才成交。
  const ask = async (title: string, content: string, confirmText: string, cancelText: string) => {
    const ok = await new Promise<boolean>((resolve) => {
      uni.showModal({
        title,
        content,
        confirmText,
        cancelText,
        success: (r) => resolve(!!r.confirm),
        fail: () => resolve(false),
      })
    })
    swallowKeyupCleanup?.()
    return ok
  }
  // t393：键盘触发时，同一次按键的 keyup 不得当成弹层里的「确认」。
  const key = normalizeKey((keyEvent as KeyboardEvent | undefined)?.key ?? '')
  if (key === 'enter' || key === ' ') swallowNextKeyup(key)
  // #673：一次确认对应一份确定报价；两次确认前后都重新核对服务端最新价目与发放内容，
  // 若运营调价则中止本次交易并刷新页面，让玩家按新报价重新确认，绝不按未确认的新价扣款。
  const offerKey = (m: Record<string, number>) =>
    JSON.stringify(Object.entries(m ?? {}).filter(([, v]) => v > 0).sort(([a], [b]) => a.localeCompare(b)))
  const ensureOfferUnchanged = async (): Promise<boolean> => {
    try {
      const fresh = await api.fetchShop()
      const list = Array.isArray(fresh) ? fresh : (fresh?.items ?? [])
      const current = (list as ShopItem[]).find((x: ShopItem) => x.id === it.id)
      if (current && offerKey(current.price) === offerKey(it.price) && offerKey(current.payload) === offerKey(it.payload)) {
        return true
      }
      uni.showToast({ title: '商品价格或发放内容已更新，请重新确认后购买', icon: 'none' })
      await load()
      return false
    } catch {
      uni.showToast({ title: '暂时无法核实最新价格，请稍后重试', icon: 'none' })
      return false
    }
  }
  const first = await ask(
    '确认购买',
    `购买「${it.name}」？将花费 ${priceText(it)}。（${affordHint(it)}）`,
    '继续',
    '取消',
  )
  if (!first || !(await ensureOfferUnchanged())) {
    buyingId.value = 0
    return
  }
  const confirmed = await ask('确认支付', `再确认一次：花 ${priceText(it)} 购买「${it.name}」？`, '确认购买', '放弃')
  if (!confirmed) buyingId.value = 0
  if (!confirmed) return
  try {
    await api.buyItem(it.id)
    // 购买同时改变「买了几个」与「余额」，两者都必须以服务端为准：
    // 本地加 1 会在限次边界上显示还能买，而服务端已经拒绝。
    await load()
    // R35 成功反馈：只有刚买的那一行闪烁，玩家一眼确认「买的是这件」
    if (boughtTimer) clearTimeout(boughtTimer)
    justBoughtId.value = it.id
    boughtTimer = setTimeout(() => {
      justBoughtId.value = 0
      boughtTimer = null
    }, 1200)
    uni.showToast({ title: '购买成功', icon: 'none' })
  } catch (e) {
    // R84 失败行红闪：明确「是这一件没买成」，而不是只弹一个 toast
    if (failedTimer) clearTimeout(failedTimer)
    justFailedId.value = it.id
    failedTimer = setTimeout(() => {
      justFailedId.value = 0
      failedTimer = null
    }, 1200)
    uni.showToast({ title: (e as Error).message, icon: 'none' })
    // 失败也重拉：限次/余额可能已被别的请求改变，页面此刻是陈旧的。
    await load()
  } finally {
    buyingId.value = 0
  }
}

/** 首屏 onMounted 与 onShow 同时到达；用 initialLoadDone 挡首屏重复请求。 */
let initialLoadDone = false
onShow(() => {
  if (initialLoadDone) void load()
})

onMounted(async () => {
  if (!store.loggedIn) await store.login()
  await load()
  initialLoadDone = true
})

/** R3 FilterBar：只过滤展示分组，不改动服务端下发的 groups 数据与购买逻辑。 */
const r3Group = ref('')
const r3Groups = computed(() => r3Group.value ? groups.value.filter((g) => g.key === r3Group.value) : groups.value)

function soldOutGroup(g: { items: ShopItem[] }): boolean {
  return g.items.length > 0 && g.items.every((it) => soldOut(it))
}

const r3AiShop = computed(() => {
  const available = items.value.filter((item) => !soldOut(item) && Object.values(item.payload).some((count) => count > 0))
  const free = available.find((item) => !Object.values(item.price).some((price) => price > 0))
  const it = free ?? available.find((item) => walletKnown.value && Object.entries(item.price).every(([kind, price]) => price <= availableAmount(kind)))
  if (!it) return null
  return {
    id: it.id,
    name: it.name,
    reason: free ? '今日可免费领取' : '当前余额足够购买',
    conclusion: `${it.name}：${priceText(it)}`,
    basis: free ? '优先展示未领完的免费补给' : '按商品顺序展示首件未售罄且余额足够的商品',
  }
})
function r3FocusShopItem(id: number) {
  if (!id) return
  r3Group.value = ''
  void nextTick(() => {
    uni.pageScrollTo({ selector: '#shop-' + id, duration: 250 })
  })
}
</script>

<style scoped>
.shop-details { padding: 16rpx 0; text-align: center; }
/* G126 性价比对照 */
.value-group { margin: 12rpx 0; }
.value-row { display: flex; flex-direction: row; justify-content: space-between; padding: 6rpx 0; font-size: 24rpx; }
.value-row .mono { color: var(--ok); }

/* G113 买空限购成本 */
.clear-cost-row { display: flex; flex-wrap: wrap; gap: 8rpx; }
.clear-cost-chip { background: var(--panel-2); border-radius: 8rpx; padding: 6rpx 12rpx; font-size: 22rpx; }
.cc-gap { color: var(--bad); }
.cc-ok { color: var(--ok); }

/* G82 今日产出总览 */
.supply-chips { display: flex; flex-wrap: wrap; gap: 8rpx; }
.supply-chip {
  background: var(--fire-soft);
  color: var(--fire);
  border-radius: 999rpx;
  padding: 6rpx 16rpx;
  font-size: 22rpx;
}

.wallet-bar {
  display: flex;
  flex-direction: row;
  gap: 12rpx;
  padding: 0 0 16rpx;
}
.wallet-bar :deep(svg) {
  color: var(--fire);
}
/* t975：钱包余额拉取失败的可见提示 + 重试 */
.wallet-error {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 12rpx;
  margin: -8rpx 0 16rpx;
  font-size: 24rpx;
  color: var(--bad);
}
.wallet-error-text {
  flex: 1;
}
.wallet-retry {
  color: var(--accent);
  font-weight: 600;
}
/* R77 分组商品计数 */
.group-count {
  margin-left: 12rpx;
  font-size: 20rpx;
  color: var(--dim);
  font-weight: 400;
}

.shop-row {
  display: flex;
  align-items: center;
  gap: 16rpx;
  padding: 20rpx 0;
  border-bottom: 1rpx solid var(--border-soft);
}
.shop-row:last-child {
  border-bottom: none;
}

/* R84 购买失败：刚失败的那一行红闪 */
.shop-row.buy-failed {
  animation: buy-failed 0.6s ease-out;
}

@keyframes buy-failed {
  0% { background: rgba(255, 123, 114, 0.28); }
  100% { background: rgba(255, 123, 114, 0); }
}

/* R35 购买成功：刚买的那一行短促高亮 */
.shop-row.bought-flash {
  animation: bought-flash 0.6s ease-out;
  background: var(--ok-soft, rgba(126, 231, 135, 0.1));
}

@keyframes bought-flash {
  0% { background: rgba(126, 231, 135, 0.28); }
  100% { background: rgba(126, 231, 135, 0); }
}
.skill-name {
  font-size: var(--fs-md);
  font-weight: 600;
}
.link-cant-afford {
  color: var(--bad);
}
.price-text {
  color: var(--warn);
  font-size: var(--fs-base);
  font-weight: 700;
  margin-top: 4rpx;
  font-variant-numeric: tabular-nums;
}
/* 每日限购 mini 进度条（100 轮打磨 R17） */
.limit-wrap {
  margin-top: 6rpx;
}
.limit-bar {
  width: 100%;
  height: 8rpx;
  background: var(--panel-3);
  border-radius: 4rpx;
  overflow: hidden;
}
.limit-fill {
  height: 100%;
  border-radius: 4rpx;
  background: var(--fire);
  transition: width 0.3s ease-out;
}
.limit-fill.full {
  background: var(--ok);
}
.limit-text {
  font-size: 22rpx;
  margin-top: 4rpx;
}
.skill-act {
  flex-shrink: 0;
  margin-left: 16rpx;
}

.shop-sold-out { display: block; padding: 12rpx 0 4rpx; font-size: 22rpx; }
</style>
