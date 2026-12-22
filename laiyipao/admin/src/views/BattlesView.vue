<script setup lang="ts">
import PageSkeleton from "@/components/PageSkeleton.vue"
import AiInsightCard from "@/components/AiInsightCard.vue"
import LoadErrorAlert from "@/components/LoadErrorAlert.vue"
import OffsetCapHint from "@/components/OffsetCapHint.vue"
import { buildAdminAiInsight } from '@/utils/adminAiInsight'
import {onMounted, ref, computed, onActivated} from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import {
  fetchBattles,
  fetchBattleDetail,
  verifyBattle,
  exportBattlesCsv,
  type AdminBattleDetailView,
  type AdminBattleView,
  type VerifyResult,
} from '@/api'
import { fetchReactionLabels, labelOfReaction, type ReactionLabels } from '@/reactions'
import { csvDataRowCount, exportDateLabel, fmtTime } from '@/utils/format'
import { cappedTotal } from '@/utils/offsetPager'
import { useAdminRole } from '@/utils/adminRole'

// t32：验真会写回核对计数，是写操作；只读账号不得提交。
const { isReadonly } = useAdminRole()

/** 空态文案（2026-10-21 P5-8）：空表要说清「为什么空」。 */
const emptyText = '没有匹配的战报'
const loading = ref(false)
// 列表拉取失败：持久错误态（toast 会消失，空表却会一直留着）
const loadError = ref('')
const battles = ref<AdminBattleView[]>([])
const total = ref(0)
const userId = ref<number | undefined>(undefined)
const levelId = ref<number | undefined>(undefined)
// 结果筛选（2026-11-01 新一轮第 44 轮）：win / lose，空 = 不限。
const result = ref('')

/** 反应 key → 中文名。取自服务端（见 `@/reactions`）。 */
const reactionLabel = ref<ReactionLabels>({})

const detailDrawer = ref(false)
// 2026-10-21（P2-1）：详情现在有**自己的类型**（服务端返回战报详情本身），
// 不再是「列表行 + Record<string, unknown>」——
// 后者让抽屉里 14/16 个字段恒空，而没有任何一个地方会报错。
const detail = ref<AdminBattleDetailView | null>(null)

/**
/**
 * 内部一致性检查：kills + leaked 不应**超出**该关的总怪数（生成器权威值）。
 * 超出 = 上报数据被构造过（刷了不存在的怪）—— 正是服务端 ValidateSettle
 * 要拦的情况。修前这里只判 `=== 0`（无接触），其余一律「守恒」，
 * 没有任何总怪数来源，伪造战报的「一致性」列永远绿。
 */
function consistencyTag(b: AdminBattleView): { text: string; type: 'success' | 'warning' | 'danger' } {
  if (b.kills + b.leaked === 0) return { text: '无接触', type: 'warning' }
  const total = Number(b.total_enemies ?? 0)
  if (total > 0 && b.kills + b.leaked > total) {
    return { text: `可疑（击杀+漏怪 ${b.kills + b.leaked} 超总怪数 ${total}）`, type: 'danger' }
  }
  return { text: '守恒', type: 'success' }
}

/** 暴走的对局：反应数远高于击杀数 → 极可能在刷反应计数 */
function reactionAbuse(b: AdminBattleView): boolean {
  return b.reactions > 0 && b.kills > 0 && b.reactions / b.kills > 30
}

/**
 * 本场战报的验真标签（三态）。
 *
 * ⚠️ `0 / 0` 是**未验真 = 未知**，不是「一致」。
 * 与 `UsersView.verifyTag` 语义完全一致 —— 同一个概念在两个页面
 * 必须说同一套话，否则运营会以为「用户页说一致、战报页说未验真」是矛盾。
 */
function verifyTag(b: AdminBattleView): { text: string; type: 'info' | 'success' | 'danger' } {
  const checked = b.verify_checked ?? 0
  const mismatched = b.verify_mismatched ?? 0
  if (mismatched > 0) return { text: `不匹配 ${mismatched}/${checked}`, type: 'danger' }
  if (checked === 0) return { text: '未验真', type: 'info' }
  return { text: `一致 ${checked}`, type: 'success' }
}

const onlyMismatched = ref(false)

/**
 * 日期范围（2026-10-31 新一轮第 14 轮）。
 * `el-date-picker` value-format="YYYY-MM-DD"，v-model 直接是字符串数组。
 * date_to 传 YYYY-MM-DD 即可，服务端 queryTimeEnd 会补成当天 24:00
 * 的半开区间（含结束当天），前端不可再自行 +1 天。
 */
const dateRange = ref<[string, string] | null>(null)

/**
 * 2026-10-21（P5-1）：分页。
 *
 * 此前战报列表**只能看前 50 条** —— 而「共 N 条」显示的其实是
 * **这次返回了几条**，不是真实总数。战报表可以上万行，
 * 于是「第 51 条之后的战报根本看不到」。
 */
const PAGE_SIZE = 50
const page = ref(1)

const filterParams = computed(() => ({
  user_id: userId.value,
  level_id: levelId.value,
  limit: PAGE_SIZE,
  offset: (page.value - 1) * PAGE_SIZE,
  only_mismatched: onlyMismatched.value || undefined,
  // 日期范围（2026-10-31 新一轮第 14 轮）：date_from/date_to 原样传，服务端含结束当天
  date_from: dateRange.value?.[0] || undefined,
  date_to: dateRange.value?.[1] || undefined,
  // 结果筛选（2026-11-01 新一轮第 44 轮）
  result: result.value || undefined,
}))

/**
 * F-10-3 标杆重构：本页速览指标带。
 * 从当前页 battles 确定性派生（胜率 / 验真异常 / 守恒可疑），不新增接口、不引入随机。
 * 让运营打开战报第一眼就看到「本页有没有异常」，而不是先扫 16 列等权表格。
 */
const battleSummary = computed(() => {
  const rows = battles.value
  const n = rows.length
  const wins = rows.filter((b) => b.result === 'win').length
  const mismatched = rows.filter((b) => (b.verify_mismatched ?? 0) > 0).length
  const suspicious = rows.filter((b) => {
    const tot = Number(b.total_enemies ?? 0)
    return tot > 0 && b.kills + b.leaked > tot
  }).length
  return {
    count: n,
    winRate: n === 0 ? '—' : `${((wins / n) * 100).toFixed(1)}%`,
    mismatched,
    suspicious,
  }
})

/** R5：AI 洞察结论从当前页战报数据确定性推导。 */
const aiInsight = computed(() => buildAdminAiInsight('battles', { battles: battles.value }))

/** R5：智能空态动作 —— 清空筛选并重载。 */
function resetFilters() {
  userId.value = undefined
  levelId.value = undefined
  result.value = ''
  onlyMismatched.value = false
  dateRange.value = null
  page.value = 1
  load()
}

const router = useRouter()

/**
 * 打开指定玩家的用户详情（2026-11-01 新一轮第 38 轮）。
 * 跳到用户管理页并携带 user_id，UsersView 挂载时会自动打开详情抽屉。
 */
function openUserDetail(userId: number) {
  router.push({ path: '/admin/users', query: { user_id: String(userId) } })
}

/**
 * 复制回放哈希（2026-11-01 新一轮第 85 轮）。
 * 运营把哈希贴到工单或外部重放工具时无需手选长字符串。
 */
async function copyReplayHash(hash: string) {
  if (!hash) return
  try {
    await navigator.clipboard.writeText(hash)
    ElMessage.success('回放哈希已复制')
  } catch {
    ElMessage.error('复制失败，请手动选择复制')
  }
}

/**
 * 复制战报 ID（2026-11-01 新一轮第 92 轮）。
 * 运营把 battle_id 贴到工单/外部重放工具时无需手动选中。
 */
async function copyBattleId(id: number) {
  try {
    await navigator.clipboard.writeText(String(id))
    ElMessage.success(`已复制战报 ID ${id}`)
  } catch {
    ElMessage.error('复制失败，请手动选择复制')
  }
}

let loadSeq = 0

async function load() {
  const seq = ++loadSeq
  loading.value = true
  loadError.value = ''
  try {
    // 反应名与战报并发取。反应名失败**不**阻断战报列表 ——
    // 少了它只是战报详情里的反应 chip 显示原始 key，列表本身仍然可用。
    // 所以这里用 allSettled 而不是 all：把「锦上添花」和「必需」分开处理。
    const [res, labels] = await Promise.all([
      fetchBattles(filterParams.value),
      fetchReactionLabels().catch(() => null),
    ])
    // 筛选/分页切换会让多份 load 并发；旧请求后到不得覆盖新筛选的结果。
    if (seq !== loadSeq) return
    battles.value = res.items
    total.value = res.total
    reactionLabel.value = labels ?? reactionLabel.value
  } catch (e) {
    if (seq !== loadSeq) return
    loadError.value = (e as Error).message
    ElMessage.error(`战报加载失败：${(e as Error).message}`)
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

/**
 * 导出战报列表 CSV（2026-10-30 实质优化第 13 轮）。
 *
 * 过滤条件与列表一致（user_id / level_id / only_mismatched）。
 * readonly 角色也可导出（读操作）。下载文件名带日期。
 */
async function onExportCsv() {
  try {
    const blob = await exportBattlesCsv({
      user_id: userId.value,
      level_id: levelId.value,
      only_mismatched: onlyMismatched.value || undefined,
      // 日期范围（2026-10-31 新一轮第 14 轮）：与列表过滤同口径
      date_from: dateRange.value?.[0] || undefined,
      date_to: dateRange.value?.[1] || undefined,
      // 结果筛选（2026-11-01 新一轮第 44 轮）：与列表同口径
      result: result.value || undefined,
    })
    // 导出是全量筛选结果，条数必须来自实际 CSV，不能用当前页列表长度。
    const exportedCount = csvDataRowCount(await blob.text())
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `battles_${exportDateLabel()}.csv`
    document.body.appendChild(a)
    a.click()
    a.remove()
    URL.revokeObjectURL(url)
    ElMessage.success(`已导出 ${exportedCount} 条战报（当前筛选结果）`)
  } catch (e) {
    ElMessage.error(`导出失败：${(e as Error).message}`)
  }
}

// 详情请求序号（第 60 轮）：先点 A 再点 B 时，A 的迟到响应不得覆盖 B 的详情。
// UsersView.openDetail 早已用同款 detailReqSeq 守卫，这里补上。
let detailReqSeq = 0

async function openDetail(row: AdminBattleView) {
  const seq = ++detailReqSeq
  // 换一条战报就把上一次的输入与结果清掉 —— 否则会把 A 的比对结果
  // 看成 B 的结论，而两个都是合法的界面状态。
  verifyHashInput.value = ''
  verifyResult.value = null
  try {
    const res = await fetchBattleDetail(row.id)
    if (seq !== detailReqSeq) return
    detail.value = res.battle
    detailDrawer.value = true
  } catch (e) {
    if (seq !== detailReqSeq) return
    ElMessage.error((e as Error).message)
  }
}

const verifyHashInput = ref('')
const verifyResult = ref<VerifyResult | null>(null)
const verifying = ref(false)

async function submitVerify() {
  if (isReadonly.value) return
  if (!detail.value || verifying.value) return
  if (!verifyHashInput.value.trim()) {
    ElMessage.warning('请先粘贴重放算出的哈希')
    return
  }
  verifying.value = true
  try {
    verifyResult.value = await verifyBattle(detail.value.id, verifyHashInput.value.trim())
    // 验真会写回该战报的核对计数（verify_checked / verify_mismatched），
    // 列表的验真列、筛选「只看验真不匹配」与本页 KPI 都从它派生。
    // 不重拉 = 运营看到「结论已出」，但列表计数还是旧的。
    await load()
  } catch (e) {
    ElMessage.error(`验真失败：${(e as Error).message}`)
  } finally {
    verifying.value = false
  }
}

/**
 * R47：验真 CTA 只定位到同抽屉已有验真区，不自动提交/不自动填哈希。
 */
function scrollToVerify() {
  const el = document.querySelector<HTMLElement>('.verify-row')
  if (!el) return
  el.scrollIntoView({ behavior: 'smooth', block: 'center' })
}

function fmtDur(ms: number): string {
  return `${(ms / 1000).toFixed(1)}s`
}

/**
 * 元素 / 反应使用分布。
 *
 * 2026-10-21（P2-1）：服务端现在直接下发**对象**（`map[string]int64`），
 * 不再是 JSON 字符串 —— 所以这里不需要 parse 了。
 * 旧的 parseObj 是「形状不确定就什么都往里塞」的兜底，
 * 它恰好是「字段名拼错不报错」的帮凶之一：解析失败返回 {}，
 * 页面就显示「无记录」，而真相是「字段名不对」。
 */
function usageEntries(v: Record<string, number> | undefined): Array<[string, number]> {
  if (!v) return []
  return Object.entries(v)
}

const ELEMENT_LABEL: Record<string, string> = {
  fire: '焰',
  ice: '冰',
  lightning: '电',
  corrosion: '毒',
  kinetic: '动能',
}

/**
 * R16 · 逐次反应时间线（reaction-timeline-v1 消费）。
 * 展示性归因、非权威结算：仅叙事「发生了什么」，不参与 score/验真/结算。
 * 缺字段 / 空数组 / schema 不符 / 结构异常一律走诚实空态，不编造。
 */
const TIMELINE_SCHEMA = 'reaction-timeline-v1'
const TIMELINE_EMPTY_TEXT = '该战报无逐次反应记录（旧版本结算）'

interface TimelineRow {
  wave: number
  tick: number
  reaction: string
  enemyUid: number
  damageText: string
}

/** 伤害确定性格式化：整数不挂小数，非整数保留 1 位，非有限数破折号。 */
function fmtTimelineDamage(n: number): string {
  if (!Number.isFinite(n)) return '—'
  return Number.isInteger(n) ? n.toFixed(0) : n.toFixed(1)
}

const reactionTimeline = computed(() => {
  const empty = { ok: false as const, rows: [] as TimelineRow[], truncated: false, peakWave: 0, total: 0 }
  const d = detail.value as unknown as {
    reaction_timeline?: { schema_version?: string; events?: unknown[]; truncated?: boolean }
  } | null
  const tl = d?.reaction_timeline
  if (!tl || tl.schema_version !== TIMELINE_SCHEMA || !Array.isArray(tl.events)) return empty

  type Ev = Partial<{ wave: number; tick: number; reaction: string; enemy_uid: number; damage: number }>
  const rows: TimelineRow[] = []
  for (const raw of tl.events) {
    if (!raw || typeof raw !== 'object') continue
    const ev = raw as Ev
    if (!Number.isInteger(ev.wave) || (ev.wave as number) <= 0) continue
    if (!Number.isInteger(ev.tick) || (ev.tick as number) < 0) continue
    if (typeof ev.reaction !== 'string' || ev.reaction.length === 0) continue
    if (!Number.isInteger(ev.enemy_uid)) continue
    if (typeof ev.damage !== 'number' || !Number.isFinite(ev.damage)) continue
    rows.push({
      wave: ev.wave as number,
      tick: ev.tick as number,
      reaction: ev.reaction,
      enemyUid: ev.enemy_uid as number,
      damageText: fmtTimelineDamage(ev.damage),
    })
  }
  rows.sort((a, b) => a.wave - b.wave || a.tick - b.tick)
  const peakWave = rows.length ? Math.max(...rows.map((r) => r.wave)) : 0
  return {
    ok: rows.length > 0,
    rows,
    truncated: tl.truncated === true,
    peakWave,
    total: rows.length,
  }
})

onMounted(load)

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
})

/**
 * `el-table` 插槽给出的行类型是 element-plus 内部的 `DefaultRow`，
 * 它不能直接传给形参是 `AdminBattle` 的函数（TS2345），所以在调用点集中断言一次。
 *
 * cast 编译后被擦除，**运行时行为与之前逐字节相同**。
 *
 * ⚠️ 值得记一笔的是：这些调用此前**根本没有被类型检查**。
 * `components.d.ts` 不存在时 `el-table` 是未知组件、插槽行是 `any`，
 * 于是 22 处调用全部静默通过 —— 也就是说，
 * 「参数名拼错」或「形参类型改窄」这类错误在过去是**查不出来**的。
 * 断言让它们重新受检；但它断言的是**形状**，
 * 字段名本身拼错仍要靠运行时的 `undefined` 暴露。
 */
const asRow = (r: unknown) => r as AdminBattleView
</script>

<template>
  <div class="page">
    <PageSkeleton v-if="loading" />
    <div class="page-header">
      <div class="page-heading">
        <div class="page-title">战斗记录与验真</div>
      <p class="page-subtitle">
        每条记录的 <code>replay_hash</code> 都是可复现凭证：拿 <code>battle_id</code> 换回种子后本地重放，
        算出的哈希不一致即证明分数被篡改。这里<strong>不重放</strong>（重放要跑完整引擎），
        只做结构化审查与快速异常标记。
      </p>
      </div>
    </div>

    <AiInsightCard :insight="aiInsight" :loading="loading" />

    <div class="section-kicker">
      <span class="section-kicker-cn">战斗记录 · 验真与守恒审查</span>
      <span class="section-kicker-en">BATTLE REPLAY / VERIFY REVIEW</span>
    </div>

    <div class="kpi-strip" data-test="battle-summary">
      <div class="kpi-main"><div class="kpi-label">本页记录</div><div class="kpi-value tabular-nums">{{ battleSummary.count }}</div></div>
      <div class="kpi-main"><div class="kpi-label">本页胜率</div><div class="kpi-value tabular-nums">{{ battleSummary.winRate }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">验真异常</div><div class="kpi-value tabular-nums">{{ battleSummary.mismatched }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">守恒可疑</div><div class="kpi-value tabular-nums">{{ battleSummary.suspicious }}</div></div>
    </div>

    <el-card shadow="never" class="battle-table-card">
      <LoadErrorAlert :error="loadError" what="战报列表" @retry="load" />
      <div class="filter-bar">
       <div class="filter-row">
        <el-pagination
          v-if="total > PAGE_SIZE"
          v-model:current-page="page"
          :page-size="PAGE_SIZE"
          :total="cappedTotal(total, PAGE_SIZE)"
          layout="prev, pager, next, total"
          size="small"
          background
          @current-change="load"
        />
        <OffsetCapHint :total="total" :page-size="PAGE_SIZE" />
        <el-input-number
          v-model="userId"
          :controls="false"
          placeholder="用户 ID"
          style="width: 120px"
        />
        <el-input-number
          v-model="levelId"
          :controls="false"
          placeholder="关卡 ID"
          style="width: 120px"
        />
        <!-- 结果筛选（2026-11-01 新一轮第 44 轮）：只看胜/负 -->
        <el-select v-model="result" placeholder="全部结果" clearable style="width: 110px; margin-left: 8px" @change="((page = 1), load())">
          <el-option label="胜" value="win" />
          <el-option label="负" value="lose" />
        </el-select>
        <el-button @click="((page = 1), load())">筛选</el-button>
        <el-button @click="onExportCsv">导出 CSV</el-button>
       </div>
       <div class="filter-row">
        <!-- 日期范围（2026-10-31 新一轮第 14 轮）：查「今天/某时间段」的战报 -->
        <el-date-picker
          v-model="dateRange"
          type="daterange"
          range-separator="至"
          start-placeholder="开始日期"
          end-placeholder="结束日期"
          value-format="YYYY-MM-DD"
          style="margin-left: 12px"
        />
        <el-checkbox v-model="onlyMismatched" style="margin-left: 12px">
          只看验真不匹配
        </el-checkbox>
        <span class="toolbar-spacer" />
        <span class="result-count tabular-nums" aria-live="polite">共 {{ total }} 条</span>
       </div>
      </div>

      <el-table class="data-grid" :data="battles" size="small" stripe>
        <el-table-column label="ID" width="100">
          <!-- 复制战报 ID（2026-11-01 新一轮第 92 轮）：贴工单/外部重放 -->
          <template #default="{ row }">
            <span>{{ row.id }}</span>
            <el-button size="small" text type="primary" @click="copyBattleId(row.id)">复制</el-button>
          </template>
        </el-table-column>
        <el-table-column prop="user_id" label="用户" width="110">
          <!-- 点击跳转用户详情（2026-11-01 新一轮第 38 轮） -->
          <template #default="{ row }">
            <el-button link type="primary" @click="openUserDetail(row.user_id)">
              {{ row.nickname || ('#' + row.user_id) }}
            </el-button>
          </template>
        </el-table-column>
        <el-table-column prop="level_id" label="关卡" width="70" />
        <el-table-column label="结果" width="70" class-name="col-emphasis">
          <template #default="{ row }">
            <el-tag :type="row.result === 'win' ? 'success' : 'info'" size="small">
              {{ row.result === 'win' ? '胜' : '负' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="星" width="60">
          <template #default="{ row }"><span role="img" :aria-label="row.stars + ' 星'">{{ '★'.repeat(row.stars) }}</span></template>
        </el-table-column>
        <el-table-column prop="score" label="分数" width="100" />
        <el-table-column prop="kills" label="击杀" width="70" />
        <el-table-column prop="leaked" label="漏怪" width="70" />
        <el-table-column label="一致性" width="94" class-name="col-emphasis">
          <template #default="{ row }">
            <el-tag :type="consistencyTag(asRow(row)).type" size="small">{{ consistencyTag(asRow(row)).text }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="验真" width="118" class-name="col-emphasis">
          <!--
            三态。`0/0` 是「未验真 = 未知」，不是「一致」——
            与 UsersView 的验真标签说同一套话。
          -->
          <template #default="{ row }">
            <el-tag :type="verifyTag(asRow(row)).type" size="small" effect="plain">
              {{ verifyTag(asRow(row)).text }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="reactions" label="反应" width="76">
          <template #default="{ row }">
            <span :class="{ danger: reactionAbuse(asRow(row)) }">{{ row.reactions }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="heat_max" label="峰值热量" width="94" />
        <el-table-column label="时长" width="82">
          <template #default="{ row }">{{ fmtDur(row.duration_ms) }}</template>
        </el-table-column>
        <el-table-column label="时间" width="155">
          <template #default="{ row }">{{ fmtTime(row.created_at) }}</template>
        </el-table-column>
        <el-table-column label="操作" width="80" fixed="right">
          <template #default="{ row }">
            <el-button size="small" text @click="openDetail(asRow(row))">详情</el-button>
          </template>
        </el-table-column>
        <template #empty>
          <div class="empty-state" role="status" aria-live="polite">
            <div class="empty-state-glyph" aria-hidden="true">◇</div>
            <div class="empty-state-title">{{ emptyText }}</div>
            <p class="empty-state-reason">当前筛选下没有战报，清空筛选即可查看全部对局。</p>
            <el-button class="empty-state-action" size="small" @click="resetFilters">清空筛选</el-button>
          </div>
        </template>
</el-table>
    </el-card>

    <el-drawer v-model="detailDrawer" title="战报详情" size="42%">
      <template v-if="detail">
        <el-descriptions :column="2" border size="small">
          <el-descriptions-item label="battle_id">{{ detail.id }}</el-descriptions-item>
          <el-descriptions-item label="关卡">第 {{ detail.level_id }} 关</el-descriptions-item>
          <el-descriptions-item label="波次到达">{{ detail.wave_reached }}</el-descriptions-item>
          <el-descriptions-item label="分数">{{ detail.score }}</el-descriptions-item>
          <el-descriptions-item label="击杀">{{ detail.kills }}</el-descriptions-item>
          <el-descriptions-item label="漏怪">{{ detail.leaked }}</el-descriptions-item>
          <el-descriptions-item label="发射 / 命中">
            {{ detail.shots }} / {{ detail.hits }}
          </el-descriptions-item>
          <el-descriptions-item label="剩余防线血量">{{ detail.hp_left }}</el-descriptions-item>
          <el-descriptions-item label="结算后战力">{{ detail.power_after }}</el-descriptions-item>
          <el-descriptions-item label="玩家">
            <!-- 点击跳转用户详情（2026-11-01 新一轮第 63 轮）：
                 在详情里发现异常分数/反应滥用时直达玩家本体。 -->
            <el-button link
              v-if="detail.nickname"
              type="primary"
             
              @click="openUserDetail(detail.user_id)"
            >
              {{ detail.nickname }}
            </el-button>
            <span v-else>#{{ detail.user_id }}</span>
            <span class="muted">（#{{ detail.user_id }}）</span>
          </el-descriptions-item>
          <el-descriptions-item label="结果">
            <el-tag :type="detail.result === 'win' ? 'success' : 'danger'" size="small">
              {{ detail.result === 'win' ? '通关' : '失败' }} · {{ detail.stars }} 星
            </el-tag>
          </el-descriptions-item>
          <el-descriptions-item label="峰值热量">{{ detail.heat_max }}</el-descriptions-item>
          <el-descriptions-item label="回放哈希" :span="2">
            <code class="hash">{{ detail.replay_hash }}</code>
            <!-- 复制哈希（2026-11-01 新一轮第 85 轮）：贴到工单/外部重放工具 -->
            <el-button size="small" text type="primary" style="margin-left: 8px" @click="copyReplayHash(detail.replay_hash)">
              复制
            </el-button>
          </el-descriptions-item>
        </el-descriptions>

        <!--
          运营侧验真入口（R41 之前只有玩家能发起验真）。

          ⚠️ 这里**不会**自动重算哈希 —— 服务端没有引擎。
          运营需要用小程序验证页（或任何能跑引擎的地方）拿种子重放，
          把算出来的 hash 贴进来提交比对。
          所以这里必须把 seed 一起显示出来，否则运营无从重算。
        -->
        <div class="section-title">发起验真</div>
        <el-alert
          type="info"
          :closable="false"
          show-icon class="mb-1"
          title="本后台不重放：需要你在能跑引擎的地方用种子重放，把算出的哈希贴到下面。"
          description="该比对防的是「改了数据却没改凭证」。若上报方本身就是伪造的客户端，它可以报一个相同的哈希让结果「一致」。"
        />
        <div class="verify-row">
          <span class="muted">种子</span>
          <code class="hash">{{ detail.seed ?? '—' }}</code>
        </div>
        <div class="verify-row">
          <el-input
            v-model="verifyHashInput"
            placeholder="粘贴重放算出的 replay_hash"
            size="small"
            style="flex: 1"
            :disabled="isReadonly"
          />
          <el-button v-if="!isReadonly" size="small" :loading="verifying" @click="submitVerify">
            提交比对
          </el-button>
        </div>
        <div v-if="verifyResult" class="verify-row">
          <el-tag :type="verifyResult.matched ? 'success' : 'danger'" size="small">
            {{ verifyResult.matched ? '一致' : '不匹配' }}
          </el-tag>
          <span class="muted">
            记录值 <code class="hash">{{ verifyResult.expected_hash }}</code>
            ／ 本次 <code class="hash">{{ verifyResult.actual_hash }}</code>
          </span>
        </div>

        <div class="section-title">元素使用分布</div>
        <div class="chip-row">
          <template v-for="[k, v] in usageEntries(detail.elements_used)" :key="k">
            <span class="chip">{{ ELEMENT_LABEL[k] ?? k }} × {{ v }}</span>
          </template>
          <span v-if="usageEntries(detail.elements_used).length === 0" class="muted">
            无记录
          </span>
        </div>

        <div class="section-title">反应使用分布</div>
        <div class="chip-row">
          <template v-for="[k, v] in usageEntries(detail.reactions_used)" :key="k">
            <span class="chip reaction">{{ labelOfReaction(reactionLabel, k) }} × {{ v }}</span>
          </template>
          <span v-if="usageEntries(detail.reactions_used).length === 0" class="muted">
            无记录 —— 这一局完全没触发反应，说明玩家在无脑堆面板
          </span>
        </div>

        <!-- R16：逐次反应时间线（展示性归因，非权威结算凭证） -->
        <div class="r16-reaction-timeline" role="status" aria-live="polite">
          <div class="r16-timeline-head">
            <span class="r16-timeline-title">AI · 反应时间线</span>
            <span v-if="reactionTimeline.ok" class="r16-timeline-summary">
              本局记录 {{ reactionTimeline.total }} 次逐次反应，集中在第 {{ reactionTimeline.peakWave }} 波
            </span>
          </div>
          <p class="r16-timeline-basis">依据：reaction_timeline.events（wave/tick/reaction/enemy_uid/damage），展示性归因、非权威结算</p>
          <button v-if="reactionTimeline.ok" type="button" class="r16-timeline-cta" @click="scrollToVerify">发起验真 →</button>
          <div v-if="!reactionTimeline.ok" class="r16-timeline-empty">{{ TIMELINE_EMPTY_TEXT }}</div>
          <template v-else>
            <div
              v-for="(row, idx) in reactionTimeline.rows"
              :key="row.wave + '-' + row.tick + '-' + row.enemyUid + '-' + idx"
              class="r16-timeline-row"
              :data-r16-wave="String(row.wave)"
            >第 {{ row.wave }} 波 · {{ labelOfReaction(reactionLabel, row.reaction) }} · #{{ row.enemyUid }} · {{ row.damageText }}伤害</div>
          </template>
          <div v-if="reactionTimeline.truncated" class="r16-truncated-note">已截断，仅显示前 200 条</div>
        </div>

        <div class="section-title">触发地形</div>
        <div class="chip-row">
          <span v-if="detail.terrain_used.length === 0" class="muted">—</span>
          <span v-for="t in detail.terrain_used" :key="t" class="chip">{{ t }}</span>
        </div>
      </template>
    </el-drawer>
  </div>
</template>

<style scoped>
/* R5：本页速览指标已并入共享 .kpi-strip（data-test=battle-summary），不重复渲染 */
/* 筛选动线拆两行：主筛选（谁/哪关/结果）与范围筛选（日期/验真/计数） */
.filter-bar { display: flex; flex-direction: column; gap: 8px; }
.filter-row { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
.filter-row:first-child { border-bottom: 1px solid var(--lyp-border); padding-bottom: 10px; }
/* 关键列强调：结果/一致性/验真的单元格数字更醒目 */
:deep(.col-emphasis .cell) { font-weight: 600; }
@media (max-width: 900px) {
  .kpi-strip { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
/* 验真区：种子 + 粘贴框 + 结果同一行的阅读节奏 */
.verify-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
}
.chip-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.chip {
  font-size: 12px;
  background: var(--lyp-panel-2);
  border-radius: 4px;
  padding: 3px 8px;
}
.chip.reaction {
  background: var(--lyp-reaction-soft);
  color: var(--lyp-success);
}
/* R16：逐次反应时间线（复用现有令牌，无新增视觉变量） */
.r16-reaction-timeline { margin: 10px 0; padding: 10px 12px; border: 1px solid var(--lyp-border); border-radius: 6px; background: var(--lyp-panel-2); }
.r16-timeline-head { display: flex; align-items: baseline; flex-wrap: wrap; gap: 10px; }
.r16-timeline-title { font-weight: 600; color: var(--lyp-success); }
.r16-timeline-summary { font-size: 12px; }
.r16-timeline-basis { margin: 6px 0; font-size: 11px; opacity: 0.75; line-height: 1.5; }
.r16-timeline-cta { font: inherit; font-size: 12px; color: var(--el-color-primary, #409eff); margin-bottom: 4px; cursor: pointer; background: none; border: 0; padding: 0; }
.r16-timeline-empty { font-size: 12px; opacity: 0.75; padding: 4px 0; }
.r16-timeline-row { font-size: 12px; padding: 3px 0; border-top: 1px solid var(--lyp-border); font-variant-numeric: tabular-nums; }
.r16-truncated-note { font-size: 11px; opacity: 0.8; margin-top: 6px; }
</style>
