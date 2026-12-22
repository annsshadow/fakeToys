<script setup lang="ts">
/**
 * 结算重算审计（R1）。
 *
 * ## 这个页面存在的理由
 *
 * 服务端开始自己重算之后，会出现一个**之前没有**的失败模式：
 * 引擎与客户端算法漂移 → 诚实玩家的上报被判不符 → 奖励被拒发。
 *
 * 它最糟的地方不是「会误伤」，而是**误伤在被发现之前不可见** ——
 * 结算返回 422，客户端显示「上报不可信」，玩家以为被作弊，
 * 运营看不出是我方算错了。发现方式是玩家投诉。
 *
 * 所以这个页面第一件要做的事，是把**闸门状态**摆在最上面：
 * 熔断触发时系统「仍在重算、仍在记录、但不再拒发」，
 * 而台账数字看起来可能完全正常。不单独指出来的话，
 * 值班的人会以为防护开着。
 */
import PageSkeleton from "@/components/PageSkeleton.vue"
import LoadErrorAlert from "@/components/LoadErrorAlert.vue"
import AiInsightCard from "@/components/AiInsightCard.vue"
import OffsetCapHint from "@/components/OffsetCapHint.vue"
import { buildAdminAiInsight } from '@/utils/adminAiInsight'
import {computed, onMounted, ref, onActivated} from 'vue'
import { useRouter } from 'vue-router'
import { useAdminRole } from '@/utils/adminRole'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  fetchRecomputes,
  fetchRecomputeStats,
  fetchRecomputeMode,
  setRecomputeMode,
  exportRecomputesCsv,
  type RecomputeView,
  type RecomputeLevelStat,
  type RecomputeModeState,
  type RecomputeSummary,
} from '@/api'
import { csvDataRowCount, exportDateLabel, fmtTime } from '@/utils/format'
import { cappedTotal } from '@/utils/offsetPager'

/** 空态文案（2026-10-21 P5-8）：空表要说清「为什么空」。 */
const emptyText = '没有匹配的重算记录'
const router = useRouter()

/**
 * 打开指定玩家的用户详情（2026-11-01 新一轮第 96 轮）。
 * 跳到用户管理页并携带 user_id，UsersView 挂载时会自动打开详情抽屉。
 */
function openUserDetail(userId: number) {
  router.push({ path: '/admin/users', query: { user_id: String(userId) } })
}

const loading = ref(false)
// 三态（t242）：加载失败时保留旧数据，在台账上方常驻错误条 + 重试；toast 仍作即时反馈。
const loadError = ref('')
// 2026-10-21（P5-6 / 二轮审计 P2-3）：readonly 账号看不到写入口。
const { isReadonly } = useAdminRole()
const statsLoading = ref(false)
const rows = ref<RecomputeView[]>([])
const total = ref(0)
const summary = ref<RecomputeSummary | null>(null)

/** R5：AI 洞察结论从统计窗口总账确定性推导。 */
const aiInsight = computed(() => buildAdminAiInsight('recomputes', { summary: summary.value }))

/**
 * 引擎侧静默失效告警。
 *
 * ⚠️ 这里**不是**再做一次判据：`status` 字段由服务端给出（见 admin
 * summary 的 EngineTotals）。前端只负责读它、决定要不要弹、以及弹什么颜色。
 *
 * 而且只能是**读** —— 判据在后端，不在前端另写一套，
 * 否则两处各写一遍、必然漂移 —— 这是 §9.2 专门留的钩子。
 */
const engineStatus = computed(() => summary.value?.engine?.status ?? '')
const engineAlertType = computed<'error' | 'warning' | null>(() => {
  const s = engineStatus.value
  if (s.startsWith('验真覆盖为 0')) return 'error'
  if (s.includes('cannot_run 偏高')) return 'warning'
  return null
})

const userId = ref<number | undefined>(undefined)
const levelId = ref<number | undefined>(undefined)
const onlyMismatch = ref(true)
/** 台账分页（2026-10-21 P2-6）：此前 limit 写死 50 且**没有分页器**，
 *  而右上角显示的是**全量** total —— 于是「第 51 条起不可达」。 */
const LEDGER_PAGE_SIZE = 50
const ledgerPage = ref(1)
const hours = ref(24)

/** 不符字段 → 中文。未知字段回落到原值，不要吞掉。 */
const FIELD_LABEL: Record<string, string> = {
  score: '分数',
  kills: '击杀',
  duration: '时长',
  hash: '重放哈希',
  leaked: '漏怪',
  replay_skills: '技能段 S',
}
function fieldLabel(f: string): string {
  return FIELD_LABEL[f] ?? f
}

/**
 * 档位标签。
 *
 * ⚠️ `mode` 与 `rejected` 是**两列**，必须分别看：
 * 熔断可以在 enforce 档把单次处置降级，此时台账里就是
 * 「mode=enforce 但 rejected=false」。合成一列就看不出这个差异，
 * 而「为什么这批没被拒」正是运营的第一个问题。
 */
function modeTag(row: RecomputeView): { text: string; type: 'info' | 'warning' | 'danger' } {
  if (row.rejected) return { text: '已拒发', type: 'danger' }
  if (row.mode === 'enforce') {
    // enforce 档却没拒 —— 只可能因为熔断把这次降级了
    return { text: 'enforce（本次降级）', type: 'warning' }
  }
  return { text: row.mode, type: 'info' }
}

/** 重算值缺席时显示「—」而不是 0。见 `RecomputeSide` 的注释。 */
function recomputedText(row: RecomputeView): string {
  if (!row.recomputed) return '—'
  const r = row.recomputed
  return `${r.score} / ${r.kills} / ${r.duration_ms}ms`
}

function reportedText(row: RecomputeView): string {
  const r = row.reported
  return `${r.score} / ${r.kills} / ${r.duration_ms}ms`
}

/** 百分比。千分比整数除法，避免浮点尾数（1200‰ 显示成 1199.99%）。 */
function pct(permille: number): string {
  return `${(permille / 10).toFixed(1)}%`
}

/**
 * 不符率的严重度。
 *
 * 阈值直接取服务端下发的 `breaker_rate_permille`，**不在前端另设一个** ——
 * 两处各写一个数字的话，改了服务端那个前端就会开始
 * 「显示红色但其实没熔断」，或者反过来。
 */
function rateType(permille: number, sum: RecomputeSummary | null): 'success' | 'warning' | 'danger' {
  if (!sum) return 'info' as never
  const limit = sum.breaker_rate_permille
  if (permille >= limit) return 'danger'
  if (permille >= Math.floor(limit / 2)) return 'warning'
  return 'success'
}

/**
 * 「漂移 or 作弊」的提示语。
 *
 * ⚠️ 这是**提示**不是判定 —— 判定需要人工看具体行。
 *   措辞刻意不给结论，因为给错的结论比不给更糟：
 *   运营可能照着「这是引擎 bug」去回滚，而实际是有人在作弊。
 */
function shapeHint(level: RecomputeLevelStat): string {
  if (level.total === 0 || level.mismatched === 0) return ''
  const rate = level.mismatched / level.total
  if (rate >= 0.5) {
    return level.max_user_mismatches >= level.mismatched
      ? '少数几个号占满全部不符 → 像作弊'
      : '几乎所有玩家都不符 → 像引擎漂移'
  }
  if (level.max_user_mismatches === level.mismatched && level.mismatched > 0) {
    return '不符全部来自同一个号 → 像作弊'
  }
  return ''
}

// 统计窗口下拉 @change 与刷新按钮均可连续触发且无 loading 守卫：
// 迟到的旧窗口慢响应不得覆盖新 summary，与 load() 的 loadSeq 同款。
let statsLoadSeq = 0
async function loadStats() {
  const seq = ++statsLoadSeq
  statsLoading.value = true
  try {
    const res = await fetchRecomputeStats(hours.value)
    if (seq !== statsLoadSeq) return
    summary.value = res
  } catch (e) {
    if (seq !== statsLoadSeq) return
    // 总账拿不到时**不能**把列表一起阻断：列表是逐条证据，
    // 总账只是个概览。反过来（只有概览没证据）才是没用的。
    ElMessage.warning(`总账加载失败：${(e as Error).message}`)
    summary.value = null
  } finally {
    if (seq === statsLoadSeq) statsLoading.value = false
  }
}

/**
 * 重算档位（2026-10-21 P3-3）。
 *
 * 此前档位**没有任何入口** —— 运营知道有「档位」这回事，
 * 却既看不到当前是哪个档、也切不了。而把 enforce 改成 off
 * 等于**关掉反作弊校验**，所以它必须是一次显式的、留痕的动作。
 */
const modeState = ref<RecomputeModeState | null>(null)
const modeSaving = ref(false)

/** 档位的中文名 + 各自意味着什么。 */
const MODE_LABEL: Record<string, { text: string; desc: string }> = {
  off: { text: '关闭', desc: '完全不重算、不记录台账 —— 等于关掉反作弊校验。' },
  shadow: { text: '影子', desc: '照常重算并记录，但**不拒发**奖励（只观察，不处置）。' },
  enforce: { text: '强制', desc: '重算且不符即拒发奖励（正常的防护档）。' },
}

async function loadMode() {
  try {
    modeState.value = await fetchRecomputeMode()
  } catch (e) {
    // 拿不到档位**不阻断**审计页：台账才是这个页面的主内容。
    ElMessage.warning(`档位读取失败：${(e as Error).message}`)
    modeState.value = null
  }
}

async function switchMode(next: string) {
  // t13：模板里的 v-if 只是界面提示，不是权限边界。
  // 直接调函数（键盘快捷键、状态竞态重渲染、未来的代码路径）时也必须 fail-closed，
  // 否则只读账号仍能把反作弊档位切到 off —— 这是全站最危险的写操作之一。
  if (isReadonly.value) return
  if (modeSaving.value || next === modeState.value?.mode) return
  const info = MODE_LABEL[next]
  try {
    await ElMessageBox.confirm(
      `把重算档位切到「${info?.text ?? next}」？${info?.desc ?? ''}` +
        (next === 'off' ? '\n\n**这等于关掉反作弊校验。**' : ''),
      '切换重算档位',
      { type: next === 'off' ? 'error' : 'warning' },
    )
  } catch {
    return // 取消
  }
  modeSaving.value = true
  try {
    modeState.value = await setRecomputeMode(next)
    ElMessage.success(`档位已切到 ${next}`)
  } catch (e) {
    ElMessage.error(`切档失败：${(e as Error).message}`)
  } finally {
    modeSaving.value = false
  }
}

let loadSeq = 0
async function load() {
  const seq = ++loadSeq
  loading.value = true
  loadError.value = ''
  try {
    const res = await fetchRecomputes({
      user_id: userId.value,
      level_id: levelId.value,
      only_mismatch: onlyMismatch.value || undefined,
      limit: LEDGER_PAGE_SIZE,
      offset: (ledgerPage.value - 1) * LEDGER_PAGE_SIZE,
    })
    if (seq !== loadSeq) return
    rows.value = res.items
    total.value = res.total
  } catch (e) {
    if (seq !== loadSeq) return
    loadError.value = (e as Error).message
    ElMessage.error(`重算台账加载失败：${(e as Error).message}`)
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

/**
 * 导出重算台账 CSV（2026-11-01 新一轮第 45 轮）。
 * 与列表同口径的 only_mismatch / user_id / level_id 筛选；
 * readonly 角色也可导出（读操作）。下载文件名带日期。
 */
async function onExportCsv() {
  try {
    const blob = await exportRecomputesCsv({
      user_id: userId.value,
      level_id: levelId.value,
      only_mismatch: onlyMismatch.value || undefined,
    })
    // 导出是全量筛选结果，条数必须来自实际 CSV，不能用当前页列表长度。
    const exportedCount = csvDataRowCount(await blob.text())
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `recomputes_${exportDateLabel()}.csv`
    document.body.appendChild(a)
    a.click()
    a.remove()
    URL.revokeObjectURL(url)
    ElMessage.success(`已导出 ${exportedCount} 条重算记录（当前筛选结果）`)
  } catch (e) {
    ElMessage.error(`导出失败：${(e as Error).message}`)
  }
}

/**
 * 复制 battle_id（2026-11-01 新一轮第 88 轮）。
 * 运营追查某场重算对应的战报时，把 battle_id 贴到工单/战报搜索。
 */
async function copyBattleId(battleId: number) {
  try {
    await navigator.clipboard.writeText(String(battleId))
    ElMessage.success(`已复制 battle_id ${battleId}`)
  } catch {
    ElMessage.error('复制失败，请手动选择复制')
  }
}

function reloadAll() {
  // 两个请求并发：任一失败各自的提示里已经写明了后果，
  // 所以这里不串行 —— 串行会让一次总账超时把证据列表也拖住。
  return Promise.all([load(), loadStats(), loadMode()])
}

onMounted(reloadAll)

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
reloadAll()
})

/**
 * `el-table` 插槽给出的行类型是 element-plus 内部的 `DefaultRow`，
 * 不能直接传给形参是具体类型的函数（TS2345），所以在调用点集中断言一次。
 *
 * cast 编译后被擦除，**运行时行为与逐个 `any` 完全相同**。
 *
 * ⚠️ 与 `BattlesView.asRow` 同源：那个文件曾记录过 —
 *   `components.d.ts` 缺失时 `el-table` 的插槽行是 `any`，
 *   于是几十处调用**全部静默通过类型检查**。
 *   断言让它们重新受检；但它只断言**形状**，
 *   字段名本身拼错仍要靠运行时的 `undefined` 暴露。
 */
const asRow = (r: unknown) => r as RecomputeView
const asLevel = (r: unknown) => r as RecomputeLevelStat
</script>

<template>
  <div class="page">
    <PageSkeleton v-if="loading" />
    <!--
      重算档位（2026-10-21 P3-3）：此前它**不可读也不可改** ——
      运营知道有「档位」这回事，却看不到当前是哪个档、也切不了。

      ⚠️ `mode` 与 `configured_mode` 不一致 = 被熔断降级了
      （此时 enforce 该拒发的奖励正在**放行**）—— 这是最该被看见的状态。
    -->
    <el-card v-if="modeState" shadow="never" class="mb-2">
      <div class="toolbar">
        <span class="toolbar-label">重算档位</span>
        <el-tag
          :type="modeState.enforcing ? 'success' : 'warning'"
          size="small"
        >
          生效中：{{ modeState.mode }}
        </el-tag>
        <!--
          2026-10-21（二轮审计 P1）：熔断只影响**引擎侧**，
          不影响 S 段（真正拒发奖励的那一段）。
          此前这里写的是「已被熔断降级」，
          运营会误以为整个防护都失效了。
        -->
        <el-tag v-if="modeState.demoted" type="warning" size="small">
          引擎侧已被熔断降为 {{ modeState.engine_mode }}
        </el-tag>
        <el-tag v-if="modeState.skills_mode !== modeState.engine_mode" type="info" size="small">
          S 段：{{ modeState.skills_mode }}
        </el-tag>
        <el-tag v-if="modeState.enforcing" type="success" size="small">
          正在拒发不符上报
        </el-tag>
        <span class="toolbar-spacer" />
        <el-button
          v-for="m in ['enforce', 'shadow', 'off']"
          v-if="!isReadonly"
          :key="m"
          size="small"
          :disabled="modeSaving || modeState.configured_mode === m"
          :type="modeState.configured_mode === m ? 'primary' : 'default'"
          @click="switchMode(m)"
        >
          切到 {{ m }}
        </el-button>
      </div>
      <p class="muted" style="margin: 0">
        {{ MODE_LABEL[modeState.mode]?.desc ?? '' }}
        <template v-if="modeState.demoted">
          <br />降级原因：{{ modeState.demoted_reason || '（未记录）' }}
        </template>
      </p>
    </el-card>

    <!--
      闸门状态放在最上面，且用 alert 而不是普通卡片：
      这是唯一一个「数字正常、行为却已经变了」的状态，
      混在一堆统计卡片里就等于没有。
    -->
    <el-alert
      v-if="summary?.demoted"
      type="warning"
      show-icon
      :closable="false" class="mb-2"
      title="熔断已触发：引擎侧不再拒发奖励"
      :description="`配置档位是 ${summary.configured_mode}，但近 ${hours} 小时不符率超阈值后已自动降级为 ${summary.engine_mode}。本该拒发的上报正在被放行。原因：${summary.demoted_reason}。修复后需人工把 SETTLE_RECOMPUTE_MODE 改回 enforce —— 不会自动升档。 注意：熔断**只影响引擎侧**，S 段（replay_skills）照常拒发不符上报。`"
    />

    <!--
      引擎侧「静默失效」告警。
      这个字段比上面的融断更危险：融断时系统**还在重算、仍在记录，
      只是不再拒发**，而这里是在说「校验根本没跑过」—— 台账里也是 0 行，
      但它们的含义完全不同。随时可能就这样静默地开着防护下去。
    -->
    <el-alert
      v-if="engineAlertType"
      :type="engineAlertType === 'error' ? 'error' : 'warning'"
      show-icon
      :closable="false" class="mb-2"
      :title="engineAlertType === 'error' ? '重算从未成功：防护其实是死的' : '重算长期算不出来：被放行的理由不是没问题'"
      :description="`${engineStatus}。 verified=${summary?.engine?.verified ?? 0} / mismatch=${summary?.engine?.mismatch ?? 0} / cannot_run=${summary?.engine?.cannot_run ?? 0} / skipped=${summary?.engine?.skipped ?? 0}（从进程启动累计；settled_total=${summary?.engine?.settled_total ?? 0}）`"
    />

    <div class="page-header">
      <div class="page-heading">
        <div class="page-title">结算重算审计</div>
      <p class="page-subtitle">
        服务端重算与上报不符的记录。判读要点：<strong>不符集中在少数关卡</strong>说明引擎某段算错（回滚），
        <strong>不符只来自一个号</strong>说明玩家在作弊（封号）—— 两者的处置完全相反，不要混为一谈。
      </p>
      </div>
    </div>

    <AiInsightCard :insight="aiInsight" :loading="statsLoading" />

    <div class="section-kicker">
      <span class="section-kicker-cn">结算审计 · 重算与不符</span>
      <span class="section-kicker-en">RECOMPUTE AUDIT / DRIFT & FRAUD</span>
    </div>

    <div class="kpi-strip">
      <div class="kpi-main"><div class="kpi-label">窗口重算</div><div class="kpi-value">{{ summary?.totals.total ?? '—' }}</div></div>
      <div class="kpi-main"><div class="kpi-label">不符数</div><div class="kpi-value">{{ summary?.totals.mismatched ?? '—' }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">不符率</div><div class="kpi-value">{{ summary ? pct(summary.totals.rate_permille) : '—' }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">生效档位</div><div class="kpi-value">{{ summary?.mode ?? '—' }}</div></div>
    </div>

    <el-card shadow="never" class="mb">
      <div class="filter-bar">
      <div class="toolbar">
        <el-pagination
          v-if="total > LEDGER_PAGE_SIZE"
          v-model:current-page="ledgerPage"
          :page-size="LEDGER_PAGE_SIZE"
          :total="cappedTotal(total, LEDGER_PAGE_SIZE)"
          layout="prev, pager, next, total"
          size="small"
          background
          @current-change="load"
        />
        <OffsetCapHint :total="total" :page-size="LEDGER_PAGE_SIZE" />
        <span class="muted">统计窗口</span>
        <el-select v-model="hours" size="small" style="width: 130px" @change="loadStats">
          <el-option :value="1" label="最近 1 小时" />
          <el-option :value="24" label="最近 24 小时" />
          <el-option :value="168" label="最近 7 天" />
          <el-option :value="720" label="最近 30 天" />
        </el-select>
        <el-button size="small" :loading="statsLoading" @click="loadStats">刷新总账</el-button>
        <span class="result-count" aria-live="polite">窗口 {{ hours }}h · 共 {{ summary?.totals.total ?? 0 }} 条</span>
      </div>
      </div>

      <div v-loading="statsLoading" class="stat-row">
        <div class="stat">
          <div class="stat-label">生效档位</div>
          <div class="stat-value">
            <el-tag v-if="summary" :type="summary.enforcing ? 'success' : 'warning'" size="small">
              {{ summary.mode }}
            </el-tag>
            <span v-else class="muted">—</span>
          </div>
          <!--
            ⚠️ 2026-10-21（二轮审计 P1）：比较的是 **engine_mode**，
            不是 mode —— `mode` 现在是 S 段的档位，而 S 段**永不**被降级，
            拿它比会**永远**相等，于是这条告警会静默消失。
          -->
          <div v-if="summary && summary.configured_mode !== summary.engine_mode" class="stat-note danger">
            配置值 {{ summary.configured_mode }}，引擎侧已被降级为 {{ summary.engine_mode }}
          </div>
          <div v-if="summary && summary.skills_mode !== summary.engine_mode" class="stat-note muted">
            S 段仍是 {{ summary.skills_mode }}（照常拒发不符上报）
          </div>
        </div>
        <div class="stat">
          <div class="stat-label">重算总数</div>
          <div class="stat-value">{{ summary?.totals.total ?? '—' }}</div>
          <div class="stat-note muted">窗口自 {{ summary?.since ?? '—' }}</div>
        </div>
        <div class="stat">
          <div class="stat-label">不符数</div>
          <div class="stat-value danger">{{ summary?.totals.mismatched ?? '—' }}</div>
          <div class="stat-note muted">阈值 {{ summary?.breaker_rate_permille ?? '—' }}‰</div>
        </div>
        <div class="stat">
          <div class="stat-label">不符率</div>
          <div class="stat-value">
            <el-tag
              v-if="summary"
              :type="rateType(summary.totals.rate_permille, summary)"
              size="small"
            >
              {{ pct(summary.totals.rate_permille) }}
            </el-tag>
            <span v-else class="muted">—</span>
          </div>
          <div class="stat-note muted">
            样本 {{ summary?.totals.total ?? 0 }} / 熔断需 {{ summary?.breaker_min_samples ?? '—' }}
          </div>
        </div>
        <div class="stat">
          <div class="stat-label">已拒发</div>
          <div class="stat-value">{{ summary?.totals.rejected ?? '—' }}</div>
          <div class="stat-note muted">与不符数不等时，先看是不是被熔断了</div>
        </div>
        <div class="stat">
          <div class="stat-label">验真覆盖</div>
          <div class="stat-value">
            <el-tag
              v-if="summary?.engine"
              :type="engineAlertType === 'error' ? 'danger' : engineAlertType === 'warning' ? 'warning' : 'success'"
              size="small"
            >
              {{ summary.engine.settled_total === 0 ? '—' : Math.round(summary.engine.verified_permille / 10) + '%' }}
            </el-tag>
            <span v-else class="muted">—</span>
          </div>
          <div class="stat-note muted">
            验真 {{ summary?.engine?.verified ?? 0 }} · 不符 {{ summary?.engine?.mismatch ?? 0 }} ·
            算不出来 {{ summary?.engine?.cannot_run ?? 0 }} · 老客户端跳过 {{ summary?.engine?.skipped ?? 0 }} ·
            至今累计 {{ summary?.engine?.settled_total ?? 0 }} 局（进程内，重部署清零）
          </div>
        </div>
      </div>

      <div v-if="summary?.levels.length" class="section-title">按关卡分布</div>
      <el-table v-if="summary?.levels.length" :data="summary.levels" size="small" stripe>
        <el-table-column prop="level_id" label="关卡" width="70" />
        <el-table-column prop="total" label="重算数" width="90" />
        <el-table-column prop="mismatched" label="不符数" width="90" />
        <el-table-column label="不符率" width="110">
          <template #default="{ row }">
            <el-tag :type="rateType(asLevel(row).rate_permille, summary!)" size="small">
              {{ pct(asLevel(row).rate_permille) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="单号最高不符" width="120">
          <template #default="{ row }">{{ asLevel(row).max_user_mismatches }}</template>
        </el-table-column>
        <el-table-column label="形态提示" min-width="220">
          <template #default="{ row }">
            <span :class="{ danger: shapeHint(asLevel(row)) }">{{ shapeHint(asLevel(row)) || '—' }}</span>
          </template>
        </el-table-column>
        <template #empty>
          <div class="empty-state" role="status" aria-live="polite">
            <div class="empty-state-glyph" aria-hidden="true">◇</div>
            <div class="empty-state-title">{{ emptyText }}</div>
            <p class="empty-state-reason">当前统计窗口内没有重算记录。可切换更长的窗口重新查看。</p>
            <el-button class="empty-state-action" size="small" @click="loadStats">刷新总账</el-button>
          </div>
        </template>
</el-table>
      <div v-else class="muted" style="padding: 12px 0">窗口内没有重算记录。</div>
    </el-card>

    <el-card shadow="never">
      <div class="toolbar">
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
        <!-- 第 57 轮：改筛选必须回到第一页，否则旧页 offset 会把小结果集误判为空表（与 BattlesView 同款）。 -->
        <el-button @click="((ledgerPage = 1), load())">筛选</el-button>
        <el-checkbox v-model="onlyMismatch" style="margin-left: 12px">只看不符</el-checkbox>
        <!-- 重算台账 CSV 导出（2026-11-01 新一轮第 45 轮） -->
        <el-button style="margin-left: 12px" @click="onExportCsv">导出 CSV</el-button>
        <span class="toolbar-spacer" />
        <span class="muted">共 {{ total }} 条</span>
      </div>

      <LoadErrorAlert :error="loadError" what="重算台账" @retry="load" />
      <el-table class="data-grid" :data="rows" size="small" stripe>
        <el-table-column prop="id" label="ID" width="60" />
        <el-table-column label="战报" width="70">
          <!--
            battle_id=0 是「写战报之前就被拒」，没有战报可查。
            显示 0 会让人去查一条不存在的战报，所以显示「—」。
          -->
          <template #default="{ row }">
            <span v-if="asRow(row).battle_id === 0" class="muted" title="结算在写战报之前就被拒，没有战报 id">
              —
            </span>
            <span v-else>{{ asRow(row).battle_id }}</span>
          </template>
        </el-table-column>
        <el-table-column label="用户" width="110">
          <!-- 点击跳转用户详情（2026-11-01 新一轮第 96 轮） -->
          <template #default="{ row }">
            <el-button link
              v-if="asRow(row).nickname"
              type="primary"
             
              @click="openUserDetail(asRow(row).user_id)"
            >
              {{ asRow(row).nickname }}
            </el-button>
            <span v-else>#{{ asRow(row).user_id }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="level_id" label="关卡" width="70" />
        <el-table-column label="不符字段" min-width="140">
          <template #default="{ row }">
            <el-tag
              v-for="f in asRow(row).mismatched_fields"
              :key="f"
              type="danger"
              size="small"
              effect="plain"
              style="margin-right: 4px"
            >
              {{ fieldLabel(f) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="上报（分数/击杀/时长）" min-width="160">
          <template #default="{ row }">{{ reportedText(asRow(row)) }}</template>
        </el-table-column>
        <el-table-column label="重算" min-width="160">
          <template #default="{ row }">
            <span :class="{ muted: !asRow(row).recomputed }">{{ recomputedText(asRow(row)) }}</span>
          </template>
        </el-table-column>
        <el-table-column label="处置" width="150">
          <template #default="{ row }">
            <el-tag :type="modeTag(asRow(row)).type" size="small">{{ modeTag(asRow(row)).text }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="engine_version" label="引擎版本" width="120" />
        <el-table-column label="时间" width="155">
          <template #default="{ row }">{{ fmtTime(row.created_at) }}</template>
        </el-table-column>
        <!-- 复制 battle_id（2026-11-01 新一轮第 88 轮）：追查到战报/工单 -->
        <el-table-column label="操作" width="110" fixed="right">
          <template #default="{ row }">
            <el-button
              v-if="asRow(row).battle_id !== 0"
              size="small"
              text
              type="primary"
              @click="copyBattleId(asRow(row).battle_id)"
            >
              复制 battle_id
            </el-button>
            <span v-else class="muted">—</span>
          </template>
        </el-table-column>
        <template #empty>
          <el-empty :description="emptyText" :image-size="60" />
        </template>
</el-table>
    </el-card>
  </div>
</template>

<style scoped>
.mb {
  margin-bottom: 12px;
}
.stat-row {
  display: flex;
  flex-wrap: wrap;
  gap: 28px;
  margin-bottom: 4px;
}
.stat {
  min-width: 120px;
}
.stat-label {
  font-size: 12px;
  color: var(--lyp-muted);
}
.stat-value {
  font-size: 20px;
  font-weight: 600;
  line-height: 1.4;
}
.stat-note {
  font-size: 11px;
}
.data-grid .el-table__cell { font-variant-numeric: tabular-nums; }
</style>
