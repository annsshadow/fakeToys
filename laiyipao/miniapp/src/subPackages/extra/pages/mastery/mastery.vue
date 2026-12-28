<template>
  <view class="page-root">
    <view class="pad safe-bottom">
      <view class="section-kicker section-kicker--ai r3-enter">
        <text class="section-kicker-cn">专精作战室</text>
        <text class="section-kicker-en">MASTERY ROUTER</text>
      </view>
      <view v-if="!loading && !loadError && families.length" class="r3-kpi r3-enter">
        <view class="r3-kpi-main">
          <text class="r3-kpi-num">可用 {{ points }} 点</text>
          <text class="r3-kpi-label">已用 {{ selected.length }} / 预算 {{ budget }} 点</text>
          <text class="r3-kpi-sub">初始 3 点，每累计 1000 战斗经验再得 1 点</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ selected.length }}/{{ budget }}</text>
          <text class="r3-kpi-label">已点 / 预算</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ investedFamilies }}/{{ families.length }} 系</text>
          <text class="r3-kpi-label">已覆盖 / 总系数</text>
        </view>
      </view>
      <view v-if="!loading && !loadError && families.length" class="r3-progress-row is-ai r3-enter">
        <text class="r3-progress-label">全系进度</text>
        <view class="r3-progress"><view class="r3-progress-fill" :style="{ width: r3MasteryPct + '%' }" /></view>
        <text class="r3-progress-num">已覆盖 {{ investedFamilies }}/{{ families.length }} 系 · 节点 {{ totalInvested }}/{{ r3MasteryCap }}</text>
      </view>
      <!-- t447：主数据加载失败 ≠ 服务端没下发配置。失败时给可重试错误卡，
           不要把网络错误/500 伪装成「配置尚未下发」。 -->
      <LoadErrorCard
        v-if="!loading && loadError"
        title="专精数据加载失败"
        :message="loadError"
        @retry="load()"
      />
      <view v-else-if="!loading && r3AiMastery" class="r3-ai r3-enter">
        <view class="r3-ai-head">
          <text class="r3-ai-badge">AI</text>
          <text class="r3-ai-title">AI 建议 · 先补哪一系</text>
          <text class="r3-ai-engine">规则引擎</text>
        </view>
        <text class="r3-ai-conclusion">{{ r3AiMastery.conclusion }}</text>
        <text class="r3-ai-basis">依据：{{ r3AiMastery.basis }}</text>
        <text class="r3-ai-cta" role="button" @click="r3FocusMastery(r3AiMastery.family)" tabindex="0" @keydown.enter="r3FocusMastery(r3AiMastery.family)">切到该系树 →</text>
      </view>
      <view v-else-if="!loading && !families.length" class="r3-empty" aria-live="polite" role="status">
        <view class="r3-empty-slot">AI</view>
        <text class="r3-empty-title">还没有专精系数据</text>
        <text class="r3-empty-reason">服务端配置尚未下发，无法计算推荐投入方向。</text>
        <text class="r3-empty-action" role="button" @click="load()" tabindex="0" @keydown.enter="load()">重新加载专精</text>
      </view>
      <!-- 加载中 / 空态（2026-10-21 P6-1）-->
      <view v-if="loading" class="card" role="status" aria-busy="true" aria-label="数据加载中">
        <text class="muted">加载中…</text>
      </view>
      <template v-if="!loading && !loadError">
      <view class="card">
        <text class="muted" style="display: block">每个节点消耗 1 专精点。8 系节点效果跨系通用、同树同价，不存在「加错系」：分散点亮覆盖更多系以拿构筑评分，专攻一系更快解锁深层节点。</text>
        <text class="muted" style="display: block; margin-top: 8rpx">出战主动槽：基础 {{ activeSlotsBase }} + 专精额外 {{ extraSlotCount }} = {{ activeSlotsTotal }} 个（点亮「额外插槽」后到背包可多带 1 个主动技能）。</text>
        <!-- 重铸入口（第 150 轮）。
             没有它，`mastery_reset` 就是商店里一件「买了不知道干嘛」的商品 ——
             服务端这个端点从第 74 轮起就存在，客户端从来没接过。 -->
        <view class="reset-row">
          <text class="dim">重铸道具 {{ resetTokens }}</text>
          <text
            class="link"
            :class="{ 'link-off': resetting || selected.length === 0 || resetTokens <= 0 }"
            role="button"
            tabindex="0"
            :aria-disabled="resetting || selected.length === 0 || resetTokens <= 0 ? 'true' : 'false'"
            :aria-label="`重铸专精，重铸道具 ${resetTokens}，已点亮 ${selected.length} 个节点`"
            @click="resetMastery"
            @keydown.enter="resetMastery"
            @keydown.space.prevent="resetMastery"
          >
            <view v-if="resetting" class="spinner" style="display: inline-block" />
            {{ resetting ? '重铸中…' : '重铸' }}
          </text>
        </view>
        <text class="muted" style="display: block; margin-top: 8rpx">
          不能单独撤销。重铸消耗 1 张券，清空全部节点并返还已用的 {{ selected.length }} 点。
        </text>
        <view v-if="investedValue.length" class="invested-value">
          <text v-for="item in investedValue" :key="item.kind" class="iv-chip">{{ item.label }} +{{ item.value }}{{ MASTERY_KIND_UNIT[item.kind] }}</text>
        </view>
        <view v-if="combatEffectRows.length" class="combat-effect">
          <text class="dim effect-title">投入后实战效果（已同步到出战属性）</text>
          <view v-for="row in combatEffectRows" :key="row.label" class="effect-row">
            <text>{{ row.label }}</text>
            <text class="mono effect-val">+{{ row.value }}{{ row.unit }}</text>
          </view>
          <text class="dim">已投入 {{ coveredFamilyCount }}/{{ families.length }} 系 · 每覆盖 1 系额外 +{{ masteryDoneWeight }} 构筑评分；额外插槽直接增加可装备技能数。</text>
        </view>
        <view v-if="families.length" class="link overview-toggle" role="button" tabindex="0" :aria-pressed="showOverview" @click="showOverview = !showOverview" @keydown.enter="showOverview = !showOverview" @keydown.space.prevent="showOverview = !showOverview">{{ showOverview ? '收起全系统计 ▴' : '查看全系统计 ▾' }}</view>
      </view>

      <scroll-view scroll-x class="tab-scroll" :show-scrollbar="false">
        <view class="tab-row">
          <view
            v-for="f in families"
            :key="f.family"
            class="tab-chip"
            :class="{ active: curFamily === f.family }"
            role="button" tabindex="0" :aria-label="f.name" :aria-pressed="curFamily === f.family"
            @click="curFamily = f.family" @keydown.enter="curFamily = f.family" @keydown.space.prevent="curFamily = f.family"
          >
            {{ f.name }}
            <!-- 第六批 R61：已投点数直接写在页签上，此前只有一个小圆点看不出多少 -->
            <text v-if="invested(f.family) > 0" class="tab-invest">+{{ invested(f.family) }}</text>
          </view>
        </view>
      </scroll-view>

      <view v-if="curFamilyRole" class="card family-role">
        <text class="family-role-name">{{ curName }}系定位</text>
        <text class="muted">{{ curFamilyRole }}</text>
      </view>

      <!-- G71 专精投入总览：跨系柱状图，看清点数倾斜与各系进度 -->
      <view v-if="showOverview && familyOverview.length" class="card overview-card progress-tree">
        <view class="card-title">
          <text>专精投入总览</text>
          <text class="mono">共 {{ totalInvested }} 点</text>
        </view>
        <view v-for="f in familyOverview" :key="f.family" class="fo-row" :class="{ active: f.active }">
          <text class="dim fo-name">{{ f.name }}</text>
          <view class="fo-track r3-progress">
            <view class="fo-fill r3-progress-fill" :style="{ width: f.pct + '%' }" />
          </view>
          <text class="mono fo-val r3-progress-num">已点亮 {{ f.got }}/{{ f.cap }}</text>
        </view>
      </view>

      <!-- G128 全系 4选2 结构矩阵 -->
      <view v-if="showOverview && familyMatrix.length" class="card">
        <view class="card-title">全系结构</view>
        <view class="r3-data-grid">
        <view class="fm-row fm-head list-row">
          <text class="dim fm-name">系</text>
          <text v-for="l in [1,2,3]" :key="l" class="dim fm-cell">第{{ l }}层</text>
        </view>
        <view v-for="f in familyMatrix" :key="f.family" class="fm-row list-row">
          <text class="fm-name">{{ f.name }}</text>
          <text v-for="l in f.layers" :key="l.layer" class="fm-cell" :class="{ on: l.got > 0 }">{{ l.got }}/{{ l.cap }}</text>
        </view>
        </view>
      </view>

      <view v-if="curNodes.length" class="card mastery-tree-card">
        <view class="row" style="justify-content: space-between; align-items: baseline">
          <text class="card-title" style="margin-bottom: 0">{{ curName }}专精树</text>
          <text class="dim">已点亮 {{ invested(curFamily) }}/{{ curFamilyCap }}</text>
        </view>
        <!-- 第六批 R62：说明锁定原因，玩家不必靠点一下才收到 toast 才知道 -->
        <text class="dim" style="display: block; margin-bottom: 12rpx">
          第 2、3 层需先在上一层至少点亮 1 项；每层最多选 2 项。
          ‰ 为千分比（+10‰ 即 +1%），热量上限按百分比计。点击可选节点直接点亮。
          元素层数上限从 3 层起、最高 8 层（含宝石与关卡成长）；节点显示的「+N 层」即实际可提升层数，触顶后不再增加。
        </text>
        <!-- G135 点数规划器 -->
        <view class="point-planner">
          <text class="pp-item">剩余 {{ pointPlanner.points }} 点</text>
          <text v-if="points" class="pp-item">当前可选 {{ pointPlanner.available }} 项</text>
          <text v-else class="pp-hint">专精点已用完，继续战斗积累经验或重铸后重新分配。</text>
          <text v-if="points && pointPlanner.needFirst > 0" class="pp-hint">先点亮第 1 层 1 项即可解锁第 2 层</text>
        </view>
        <view v-for="layer in 3" :key="layer" class="layer">
          <view class="layer-head">
            <text class="layer-title">第 {{ layer }} 层</text>
            <text class="dim">已选 {{ pickedInLayer(layer) }}/2</text>
          </view>
          <view class="node-row">
            <view
              v-for="n in nodesInLayer(layer)"
              :key="n.id"
              class="node"
              :class="{
                on: selected.includes(n.id),
                locked: isLocked(n) && !selected.includes(n.id),
                selectable: !selected.includes(n.id) && !isLocked(n) && points > 0,
              }"
              role="button"
              tabindex="0"
              @click="toggle(n)"
              :aria-disabled="selected.includes(n.id) || isLocked(n) || !points || allocBusy || resetting ? 'true' : 'false'"
              :aria-label="nodeAriaLabel(n, selected.includes(n.id) ? '已点亮' : isLocked(n) ? '未解锁' : points ? '可选' : '点数不足')"
              @keydown.enter="toggle(n)"
              @keydown.space.prevent="toggle(n)"
            >
              <!-- 已点亮勾选标（100 轮打磨 R15）：三态此前只有底色差别，
                   已选与可选在深色背景下几乎不可分。加角标一眼可辨。 -->
              <view v-if="selected.includes(n.id)" class="node-check">✓</view>
              <!-- R43 可选未点亮节点给「+」脉冲，强调这里还能点 -->
              <text v-else-if="!isLocked(n) && points" class="node-plus">+</text>
              <text class="node-state">{{ selected.includes(n.id) ? '已点亮' : isLocked(n) ? (pickedInLayer(layer) >= 2 ? '本层已满' : '未解锁') : points ? '可选' : '点数不足' }}</text>
              <text class="node-name">{{ n.name }}</text>
              <text class="node-value">{{ nodeValueText(n) }}</text>
              <text class="dim node-note">{{ nodeHelp[n.kind] }}</text>
            </view>
          </view>
        </view>
      </view>
      </template>
    </view>
  </view>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, nextTick } from 'vue'
import { onShow } from '@dcloudio/uni-app'
import { useGameStore } from '@/store/game'
import * as api from '@/api/client'
import LoadErrorCard from '@/components/LoadErrorCard.vue'
import type { MasteryNode } from '@/game/types'

/** 加载中（2026-10-21 P6-1）：数据没到之前页面不能是空白 ——
 * 空白与「你什么都没有」长得一模一样，玩家不知道该等还是该重试。 */
const loading = ref(false)
/** t447：主数据加载失败的原因；与「配置为空」分开，模板据此显示可重试错误卡。 */
const loadError = ref('')
const store = useGameStore()
const showOverview = ref(false)
const budget = ref(0)
const selected = ref<number[]>([])
const points = computed(() => Math.max(0, budget.value - selected.value.length))
const activeSlotsBase = 4
const extraSlotCount = computed(() => {
  const byId = new Map<number, MasteryNode>()
  for (const f of families.value) for (const node of f.nodes ?? []) byId.set(node.id, node)
  return selected.value.reduce((n, id) => n + (byId.get(id)?.kind === 'extra_slot' ? 1 : 0), 0)
})
const activeSlotsTotal = computed(() => Math.min(12, activeSlotsBase + extraSlotCount.value))
const curFamily = ref('flame')
/** mastery_reset 道具余额（服务端 /wallet 的 tokens 下发） */
const resetTokens = computed(() => store.wallet.tokens?.['mastery_reset'] ?? 0)
const resetting = ref(false)
/** 点亮在途守卫：同一节点连点两次时第二次请求必被服务端拒绝（该节点已点亮），提示很吵 */
const allocBusy = ref(false)

const families = computed(() => store.config?.mastery_families ?? [])

const curNodes = computed<MasteryNode[]>(() => {
  const f = families.value.find((x) => x.family === curFamily.value)
  return f?.nodes ?? []
})

const curName = computed(
  () => families.value.find((x) => x.family === curFamily.value)?.name ?? curFamily.value,
)

/**
 * 按层分组的节点（2026-10-21 P6-6）。
 *
 * 此前 `nodesInLayer` 每次调用都**重新 filter 一遍** `curNodes`，
 * 而它在模板的 `v-for` 里被逐节点调用（每层 4 个节点 × 3 层），
 * `pickedInLayer` 又在里面再 filter 一次 + 对 `selected` 做 `includes`
 * —— 每帧 O(n²)。
 *
 * 改成 computed 之后只算一次。
 */
const nodesByLayer = computed(() => {
  const m = new Map<number, MasteryNode[]>()
  for (const n of curNodes.value) {
    const list = m.get(n.layer)
    if (list) list.push(n)
    else m.set(n.layer, [n])
  }
  return m
})

/** 已点亮的节点 id 集合（`includes` 在一个 Set 上是 O(1)）。 */
const selectedSet = computed(() => new Set(selected.value))

function nodesInLayer(layer: number): MasteryNode[] {
  return nodesByLayer.value.get(layer) ?? []
}

function pickedInLayer(layer: number): number {
  let n = 0
  for (const node of nodesInLayer(layer)) {
    if (selectedSet.value.has(node.id)) n++
  }
  return n
}

function isLocked(n: MasteryNode): boolean {
  if (n.layer > 1 && pickedInLayer(n.layer - 1) === 0) return true
  if (pickedInLayer(n.layer) >= 2) return true
  return false
}

function invested(family: string): number {
  const f = families.value.find((x) => x.family === family)
  if (!f) return 0
  let n = 0
  for (const node of f.nodes) {
    if (selectedSet.value.has(node.id)) n++
  }
  return n
}

/* -------------------------------------------------------------------------- */
/* G71 专精投入总览（第七批）                                                   */
/* 跨所有系的点数分布柱状图 + 剩余可点节点数，帮玩家看「专精往哪倾斜、还能点哪」。  */
/* 数据来自 families + selectedSet，纯客户端派生。                               */
/* -------------------------------------------------------------------------- */
const familyOverview = computed(() => {
  return families.value.map((f) => {
    const got = f.nodes.filter((n) => selectedSet.value.has(n.id)).length
    const cap = familyPickCap(f)
    return {
      family: f.family,
      name: f.name,
      got,
      cap,
      pct: cap > 0 ? Math.round(got / cap * 100) : 0,
      active: f.family === curFamily.value,
    }
  })
})
const totalInvested = computed(() => familyOverview.value.reduce((s, f) => s + f.got, 0))

/** 已至少点亮 1 个节点的系数量（「覆盖了几系」，比「点亮节点数」更贴近玩家决策）。 */
const investedFamilies = computed(() => familyOverview.value.filter((f) => f.got > 0).length)

/** 每系可点亮上限：每层最多 2 个（不足 2 个按实际节点数），而不是节点总数。 */
function familyPickCap(f: { nodes: MasteryNode[] }): number {
  const perLayer = new Map<number, number>()
  for (const n of f.nodes) perLayer.set(n.layer, (perLayer.get(n.layer) ?? 0) + 1)
  let cap = 0
  for (const count of perLayer.values()) cap += Math.min(2, count)
  return cap
}

/** 当前专精系的可点亮上限（与总览同口径）。 */
const curFamilyCap = computed(() => {
  const f = families.value.find((x) => x.family === curFamily.value)
  return f ? familyPickCap(f) : 0
})

/** G135 点数规划器：当前系可立即点亮的节点数 + 剩余点数够不够走完。 */
const pointPlanner = computed(() => {
  const available = curNodes.value.filter((n) => !selectedSet.value.has(n.id) && !isLocked(n)).length
  const needFirst = pickedInLayer(1) === 0 && curNodes.value.some((n) => n.layer === 2) ? 1 : 0
  return { points: points.value, available, needFirst }
})

/** G128 全系 4选2 结构矩阵：每系一行、三层，格内显示该层已选数/总数。 */
const familyMatrix = computed(() =>
  families.value.map((f) => ({
    family: f.family,
    name: f.name,
    layers: [1, 2, 3].map((layer) => {
      const nodes = f.nodes.filter((n) => n.layer === layer)
      const got = nodes.filter((n) => selectedSet.value.has(n.id)).length
      return { layer, got, cap: Math.min(2, nodes.length) }
    }),
  })),
)

/** G103 已点亮节点属性收益汇总：按 kind 分组累加 value，看清专精点换来了什么。 */
const investedValue = computed(() => {
  const m = new Map<string, number>()
  for (const f of families.value) {
    for (const n of f.nodes) {
      if (selectedSet.value.has(n.id)) {
        m.set(n.kind, (m.get(n.kind) ?? 0) + (n.kind === 'extra_slot' ? 1 : n.value))
      }
    }
  }
  // key 必须与服务端 masteryLayerKinds（internal/domain/power.go）一致 ——
  // 配置下发的节点 kind 就是这些 key，写错就会把英文原文漏给玩家。
  return [...m.entries()]
    .map(([kind, value]) => ({ kind, label: kindLabel(kind), value }))
    .sort((a, b) => b.value - a.value)
})

/** 服务端 EvaluateMastery 的实际换算：heat_cap 节点值 ×10 为百分比，其余千分比。 */
const combatEffectRows = computed(() => {
  const perKind = new Map<string, number>()
  for (const item of investedValue.value) perKind.set(item.kind, item.value)
  const rows: Array<{ label: string; value: number; unit: string }> = []
  for (const [kind, unit, label] of [
    ['reaction_mult', '‰', '反应倍率'],
    ['skill_damage', '‰', '技能伤害'],
    ['crit', '‰', '暴击率'],
    ['armor', '‰', '防线护甲'],
    ['element_cap', ' 层', '元素上限'],
    ['heat_cap', '%', '热量上限'],
    ['mechanic', '‰', '机制卡强度'],
    ['extra_slot', ' 个', '额外出战技能槽'],
  ] as const) {
    const value = perKind.get(kind)
    if (value) rows.push({ label, value, unit })
  }
  return rows
})

const coveredFamilyCount = computed(() => familyOverview.value.filter((f) => f.got > 0).length)
const masteryDoneWeight = computed(() => Number(store.config?.rating_weights?.mastery_done ?? 10))

/** 八系在战斗里提供完全相同的节点数值；区分点在于战术主题与覆盖评分。 */
const FAMILY_ROLE: Record<string, string> = {
  flame: '焰系主题：围绕燃烧与热量压迫配装；节点效果与其余系完全相同。',
  frost: '冰系主题：围绕冻结与缓速控场配装；节点效果与其余系完全相同。',
  volt: '电系主题：围绕感电与连锁反应配装；节点效果与其余系完全相同。',
  kinetic: '物理主题：围绕直伤与穿透节奏配装；节点效果与其余系完全相同。',
  light: '光系主题：围绕净化与稳定续航配装；节点效果与其余系完全相同。',
  blight: '毒系主题：围绕持续侵蚀与叠层配装；节点效果与其余系完全相同。',
  drone: '无人机主题：围绕召唤与协同火力配装；节点效果与其余系完全相同。',
  engineering: '工程主题：围绕装置与机制强化配装；节点效果与其余系完全相同。',
}
const curFamilyRole = computed(() => FAMILY_ROLE[curFamily.value] ?? '')

async function toggle(n: MasteryNode) {
  if (allocBusy.value || resetting.value) return // 与 resetMastery 共享在途守卫：两处写同一份 selected/points，防交叉提交
  if (selected.value.includes(n.id)) {
    uni.showToast({ title: '已点亮的节点需通过重置取消', icon: 'none' })
    return
  }
  if (isLocked(n)) {
    uni.showToast({ title: n.layer > 1 && pickedInLayer(n.layer - 1) === 0 ? '请先点亮上一层' : '本层已选满 2 个', icon: 'none' })
    return
  }
  if (points.value <= 0) {
    uni.showToast({ title: '专精点不足（升级可获得更多）', icon: 'none' })
    return
  }
  allocBusy.value = true
  try {
    const res = await api.allocateMastery(n.id)
    budget.value = res.points
    selected.value = res.nodes ?? []
    uni.showToast({ title: `${n.name} ${nodeValueText(n)} · 剩余 ${points.value} 点`, icon: 'none' })
    await store.refreshProfile()
  } catch (e) {
    const msg = (e as any)?.error?.message ?? (e as Error).message
    uni.showToast({ title: msg, icon: 'none', duration: 2500 })
  } finally {
    allocBusy.value = false
  }
}

let loadSeq = 0
async function load() {
  if (allocBusy.value || resetting.value) return
  const seq = ++loadSeq
  loading.value = true
  loadError.value = ''
  try {
    if (!store.config) {
      // 深链接/刷新直入或配置加载失败后重试：先确保配置到位，
      // 否则会把「尚未加载」谎报成「服务端配置尚未下发」。
      if (!store.loggedIn) {
        const ok = await store.login()
        if (!ok) throw new Error(store.loginError || '登录失败')
      }
      await store.loadConfig()
    }
    const res = await api.fetchMastery()
    if (seq !== loadSeq) return
    if (!families.value.some((family) => family.family === curFamily.value)) {
      curFamily.value = families.value[0]?.family ?? 'flame'
    }
    budget.value = res.points
    selected.value = res.nodes ?? []
  } catch (e) {
    // t447：区分主数据加载失败与配置为空——失败要让玩家看到可重试的错误，
    // 而不是被引导去相信「服务端配置尚未下发」。
    if (seq !== loadSeq) return
    loadError.value = (e as Error).message
    uni.showToast({ title: (e as Error).message, icon: 'none' })
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

/**
 * 重铸专精。
 *
 * 三条前置判断都在本地先挡掉，但**真正的裁定始终在服务端**：
 * 道具够不够、节点有没有，服务端说了算。本地挡只是为了
 * 「没有道具时不要把按钮做成可点的样子」。
 *
 * 成功之后用回执里的状态直接刷 UI —— 回执回显的就是清完之后的真实状态，
 * 再拉一次 `GET /mastery` 是白跑一趟，而且会有一个中间闪烁。
 */
async function resetMastery() {
  if (resetting.value || allocBusy.value) return // 防连点 + 与 toggle 共享在途守卫：两处写同一份 selected/points，防交叉提交
  if (resetTokens.value <= 0) {
    uni.showToast({ title: '没有重铸道具（商城可购）', icon: 'none' })
    return
  }
  if (selected.value.length === 0) {
    uni.showToast({ title: '当前没有已点亮的节点', icon: 'none' })
    return
  }
  // t446：重铸会吞掉稀有道具并清空全部节点，先确认。守卫必须在弹窗前
  // （同 shop.vue doBuy）：弹窗 await 期间 resetting 若还是 false，连点会弹多个框。
  resetting.value = true
  try {
    const ok = await new Promise<boolean>((resolve) => {
      uni.showModal({
        title: '确认重铸',
        content: `重铸将清空全部 ${selected.value.length} 个已点亮节点并消耗 1 个重铸道具（点数不变），确认？`,
        confirmText: '重铸',
        cancelText: '取消',
        success: (res) => resolve(!!res.confirm),
        fail: () => resolve(false),
      })
    })
    if (!ok) return
    const res = await api.resetMastery()
    budget.value = res.points
    selected.value = res.nodes ?? []
    // 道具余额以服务端为准：本地减 1 在并发购买时会让余额短暂不准。
    await store.refreshWallet()
    await store.refreshProfile()
    uni.showToast({ title: `已重铸，清掉 ${res.reset_cleared} 个节点`, icon: 'none' })
  } catch (e) {
    const msg = (e as any)?.error?.message ?? (e as Error).message
    uni.showToast({ title: msg, icon: 'none', duration: 2500 })
  } finally {
    resetting.value = false
  }
}

let initialLoaded = false

onMounted(async () => {
  if (!store.loggedIn) {
    const ok = await store.login()
    if (!ok) {
      loadError.value = store.loginError || '登录失败'
      return
    }
  }
  await Promise.all([load(), store.refreshWallet()])
  initialLoaded = true
})

// 从商城/背包返回时，重铸券余额与专精状态可能已变化；首次展示由 onMounted 负责。
onShow(() => {
  if (!initialLoaded || !store.loggedIn) return
  void store.refreshWallet()
  void load()
})

/** R3 AI 线索：按「已点亮最少且未满」的一系给确定性推荐，依据全部来自现有派生数据。 */
const r3MasteryCap = computed(() => families.value.reduce((sum, f) => sum + familyPickCap(f), 0))
const r3MasteryPct = computed(() => r3MasteryCap.value ? Math.round(totalInvested.value / r3MasteryCap.value * 100) : 0)
const r3AiMastery = computed(() => {
  const overview = familyOverview.value
  if (!overview.length || !points.value) return null
  const target = overview.filter((f) => f.got < f.cap).sort((a, b) => a.got - b.got)[0]
  if (!target) return null
  const weight = Number(store.config?.rating_weights?.mastery_done ?? 10)
  const covered = overview.filter((f) => f.got > 0).length
  const fresh = target.got === 0
  return {
    family: target.family,
    name: target.name,
    conclusion: fresh
      ? target.name + '系还没投入：点亮 1 个节点即可多覆盖 1 系，构筑评分 +' + weight + ' 分'
      : target.name + '系仅 ' + target.got + '/' + target.cap + ' 点，剩余 ' + pointPlanner.value.points + ' 点：优先补它',
    basis: '全系已投入 ' + totalInvested.value + '/' + r3MasteryCap.value + ' · 已覆盖 ' + covered + '/' + overview.length + ' 系（每系首点 +' + weight + ' 构筑评分）· 节点效果全系通用，点亮任意系都生效',
  }
})
function r3FocusMastery(family: string) {
  curFamily.value = family
  void nextTick(() => {
    uni.pageScrollTo({ selector: '.mastery-tree-card', duration: 250 })
  })
}

/** 专精节点 kind 的中文名（与服务端 domain/power.go 的 masteryKindNames 对齐）。
 *  服务端下发的节点 name 本身就是中文名；这里保留映射用于未知/测试数据与 aria 兜底。 */
const MASTERY_KIND_CN: Record<string, string> = {
  element_cap: '元素上限',
  reaction_mult: '反应倍率',
  heat_cap: '热量上限',
  skill_damage: '技能伤害',
  crit: '暴击率',
  extra_slot: '额外插槽',
  mechanic: '机制改造',
  armor: '防线护甲',
}

/** 节点数值单位（与服务端 EvaluateMastery 的实际换算一致）：
 *  - element_cap 加绝对层数；
 *  - reaction_mult / skill_damage / crit / mechanic / armor 按千分比累加；
 *  - heat_cap 服务端 ×10 换算为千分比，节点值 10/20/30 即 +10%/20%/30%；
 *  - extra_slot 每点一个固定 +1 槽，与节点 value 大小无关。 */
const MASTERY_KIND_UNIT: Record<string, string> = {
  element_cap: ' 层',
  reaction_mult: '‰',
  heat_cap: '%',
  skill_damage: '‰',
  crit: '‰',
  extra_slot: ' 个',
  mechanic: '‰',
  armor: '‰',
}

const nodeHelp: Record<string, string> = {
  element_cap: '可叠更多元素层', reaction_mult: '提高反应伤害', heat_cap: '更久才会过热',
  skill_damage: '提高技能伤害', crit: '更容易暴击', extra_slot: '背包出战槽 +1，可多带 1 个主动技能',
  mechanic: '强化机制卡', armor: '减少漏怪伤害',
}

function kindLabel(kind: string): string {
  return MASTERY_KIND_CN[kind] ?? kind
}

/** 节点上显示「数值 + 单位」，避免只看到 +10 不知道是 10 层、10‰ 还是 10%。 */
function nodeValueText(n: MasteryNode): string {
  if (n.kind === 'extra_slot') return '+1 个'
  const unit = MASTERY_KIND_UNIT[n.kind] ?? ''
  return `+${n.value}${unit}`
}

function nodeAriaLabel(n: MasteryNode, state: string): string {
  const kind = kindLabel(n.kind)
  const kindPart = kind && kind !== n.name ? `（${kind}）` : ''
  return `${n.name}${kindPart}${state} ${nodeValueText(n)}`
}
</script>

<style scoped>
/* G135 点数规划器 */
.point-planner { display: flex; flex-wrap: wrap; gap: 12rpx; margin-bottom: 12rpx; }
.pp-item { background: var(--kinetic-soft); color: var(--kinetic); border-radius: 8rpx; padding: 4rpx 12rpx; font-size: 22rpx; }
.pp-hint { font-size: 22rpx; color: var(--warn); }

/* G128 全系结构矩阵 */
.fm-row { display: flex; flex-direction: row; align-items: center; padding: 6rpx 0; }
.fm-head { border-bottom: 1rpx solid var(--border); }
.fm-name { flex: 1.4; font-size: 22rpx; }
.fm-cell { flex: 1; text-align: center; font-size: 22rpx; color: var(--dim); }
.fm-cell.on { color: var(--kinetic); font-weight: 600; }

/* G103 专精收益汇总 */
.invested-value { display: flex; flex-wrap: wrap; gap: 8rpx; margin-top: 12rpx; }
.iv-chip {
  background: var(--kinetic-soft);
  color: var(--kinetic);
  border-radius: 8rpx;
  padding: 4rpx 12rpx;
  font-size: 22rpx;
}

.combat-effect {
  margin-top: 14rpx;
  padding: 14rpx 16rpx;
  border-radius: 12rpx;
  border: 1rpx solid var(--border-soft);
  background: var(--panel-2);
}
.effect-title { font-size: 22rpx; display: block; margin-bottom: 8rpx; }
.effect-row { display: flex; flex-direction: row; justify-content: space-between; font-size: 24rpx; padding: 4rpx 0; }
.effect-val { color: var(--ok); font-weight: 600; }

.family-role { display: flex; flex-direction: column; gap: 6rpx; margin-bottom: 20rpx; border-left: 6rpx solid var(--kinetic); }
.family-role-name { font-size: 26rpx; font-weight: 600; color: var(--kinetic); }

/* G71 专精投入总览 */
.overview-card .card-title .mono { color: var(--kinetic); }
.fo-row { display: flex; flex-direction: row; align-items: center; gap: 12rpx; margin: 8rpx 0; }
.fo-row.active .fo-name { color: var(--kinetic); font-weight: 600; }
.fo-name { width: 140rpx; flex-shrink: 0; }
.fo-track { flex: 1; height: 10rpx; background: var(--panel-3); border-radius: 999rpx; overflow: hidden; }
.fo-fill { height: 100%; background: var(--kinetic); border-radius: 999rpx; }
.fo-val { white-space: nowrap; font-size: 22rpx; }
.overview-toggle { padding-top: 16rpx; }

.tab-scroll {
  white-space: nowrap;
  margin-bottom: 20rpx;
}

.tab-row {
  display: flex;
  flex-direction: row;
  gap: 12rpx;
}

.tab-chip {
  position: relative;
  padding: 12rpx 28rpx;
  border-radius: 999rpx;
  background: var(--panel);
  border: 1rpx solid var(--border);
  font-size: 24rpx;
  color: var(--muted);
  white-space: nowrap;
}

.tab-chip.active {
  background: rgba(201, 167, 255, 0.16);
  border-color: var(--kinetic);
  color: var(--kinetic);
}

.tab-dot {
  position: absolute;
  top: 6rpx;
  right: 8rpx;
  width: 10rpx;
  height: 10rpx;
  border-radius: 50%;
  background: var(--ok);
}

/* 第六批 R61 页签已投点数徽章 */
.tab-invest {
  margin-left: 8rpx;
  color: var(--ok);
  font-size: 20rpx;
}

.reset-row {
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  margin-top: 16rpx;
}


.layer {
  margin-bottom: 28rpx;
}

.layer-head {
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12rpx;
}

.layer-title {
  font-size: 24rpx;
  color: var(--muted);
}

.node-row {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12rpx;
}

.node-note { text-align: center; font-size: 22rpx; }

.node {
  flex: 1;
  position: relative;
  background: var(--panel-2);
  border: 1rpx solid var(--border);
  border-radius: 12rpx;
  padding: 18rpx 8rpx;
  display: flex;
  flex-direction: column;
  align-items: center;
  min-height: 110rpx;
}

.node.on {
  background: rgba(201, 167, 255, 0.16);
  border-color: var(--kinetic);
}

/* 可选未选（100 轮打磨 R15）：比锁定态更亮的可交互提示（描边 + 轻抬） */
.node.selectable {
  border-color: rgba(201, 167, 255, 0.45);
  background: var(--panel-2);
}

.node.selectable:active {
  transform: scale(0.97);
}

/* R43 可选节点「+」脉冲 */
.node-plus {
  position: absolute;
  top: 3rpx;
  right: 8rpx;
  font-size: 22rpx;
  line-height: 1;
  color: var(--epic);
  animation: node-plus-pulse 1.8s ease-in-out infinite;
}

@keyframes node-plus-pulse {
  0%, 100% { opacity: 0.5; }
  50% { opacity: 1; }
}

/* 已点亮勾选角标 */
.node-check {
  position: absolute;
  top: 4rpx;
  right: 6rpx;
  font-size: 20rpx;
  line-height: 1;
  color: var(--kinetic);
  font-weight: 700;
}

.node.locked { opacity: 0.7; }

.node-name {
  font-size: 22rpx;
  text-align: center;
}

.node-value {
  font-size: 22rpx;
  color: var(--kinetic);
  font-weight: 600;
  margin-top: 8rpx;
}
</style>
