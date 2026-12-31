<script setup lang="ts">
import PageSkeleton from "@/components/PageSkeleton.vue"
import LoadErrorAlert from "@/components/LoadErrorAlert.vue"
import OffsetCapHint from "@/components/OffsetCapHint.vue"
import {onMounted, ref, computed, onActivated} from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import { fetchDefenses, fetchAdminDefenseChallenges, exportDefenseChallengesCsv, deleteDefense, type AdminDefenseView, type AdminDefenseChallengeView } from '@/api'
import { exportDateLabel, fmtTime } from '@/utils/format'
import { cappedTotal } from '@/utils/offsetPager'
import AiInsightCard from "@/components/AiInsightCard.vue"
import { fetchAdminRecommendation, insightFromRecommendation, buildLocalRecommendation, isShieldActive } from '@/utils/recommendation'
import type { AiInsight } from '@/utils/aiInsight'
import { useAdminRole } from '@/utils/adminRole'

// t32：删除防御是写操作；只读账号不得看到入口。
const { isReadonly } = useAdminRole()

const router = useRouter()

/**
 * 打开指定玩家的用户详情（2026-11-01 新一轮第 50 轮）。
 * 跳到用户管理页并携带 user_id，UsersView 挂载时会自动打开详情抽屉。
 */
function openUserDetail(userId: number) {
  router.push({ path: '/admin/users', query: { user_id: String(userId) } })
}

/**
 * 复制防线 ID（2026-11-01 新一轮第 93 轮）。
 * 运营把 defense_id 贴到工单/追查时无需手动选中。
 */
async function copyDefenseId(id: number) {
  try {
    await navigator.clipboard.writeText(String(id))
    ElMessage.success(`已复制防线 ID ${id}`)
  } catch {
    ElMessage.error('复制失败，请手动选择复制')
  }
}

/**
 * 复制挑战记录 ID（2026-11-01 新一轮第 99 轮）。
 * 运营把挑战记录 id 贴到工单时无需手动选中。
 */
async function copyChallengeId(id: number) {
  try {
    await navigator.clipboard.writeText(String(id))
    ElMessage.success(`已复制挑战记录 ID ${id}`)
  } catch {
    ElMessage.error('复制失败，请手动选择复制')
  }
}

/** 空态文案（2026-10-21 P5-8）：空表要说清「为什么空」。 */
const emptyText = '还没有人设置防线'
const loading = ref(false)
// 列表拉取失败：持久错误态（toast 会消失，空表却会一直留着）
const loadError = ref('')
const rows = ref<AdminDefenseView[]>([])
// t88：删除会连带挑战记录；确认框关闭后请求在途时按钮仍可点，
// 按防线 id 锁住同一行的重复删除，避免二次 DELETE 与误报。
const deleteInFlight = ref(new Set<number>())
const total = ref(0)

/** R6 §1E：薄弱防线洞察（接口优先，未上线回退本地真实数据）。 */
const recInsight = ref<AiInsight | null>(null)
const aiInsight = computed<AiInsight>(() => recInsight.value ?? buildLocalRecommendation('defenses', { rows: rows.value }))

// 防线挑战记录（2026-10-31 新一轮第 30 轮）。
const challengeVisible = ref(false)
const challenges = ref<AdminDefenseChallengeView[]>([])
const challengeTotal = ref(0)
const challengePage = ref(1)
const challengeDefenseId = ref<number | undefined>(undefined)
const challengeChallengerId = ref<number | undefined>(undefined)
// 三态（t242）：挑战记录失败时保留旧数据，在表上方常驻错误条 + 重试。
const challengeLoadError = ref('')

// 挑战记录筛选/翻页可连续触发：旧响应晚到会覆盖新筛选的列表与总数，只认最新一次。
let challengeReqSeq = 0
async function loadChallenges() {
  const seq = ++challengeReqSeq
  challengeLoadError.value = ''
  try {
    const res = await fetchAdminDefenseChallenges(50, (challengePage.value - 1) * 50, {
      defense_id: challengeDefenseId.value,
      challenger_id: challengeChallengerId.value,
    })
    if (seq !== challengeReqSeq) return
    challenges.value = res.items
    challengeTotal.value = res.total ?? res.items.length
  } catch (e) {
    if (seq !== challengeReqSeq) return
    challengeLoadError.value = (e as Error).message
    ElMessage.error(`挑战记录加载失败：${(e as Error).message}`)
  }
}

/** 打开挑战记录对话框并加载第一页（2026-10-31 新一轮第 30 轮）。 */
function openChallenges() {
  challengeVisible.value = true
  challengePage.value = 1
  loadChallenges()
}

/** 挑战记录筛选变化：回到第一页并重新加载。 */
function applyChallengeFilter() {
  challengePage.value = 1
  loadChallenges()
}

/** 导出挑战记录 CSV（2026-10-31 新一轮第 32 轮）。 */
async function onExportChallengesCsv() {
  try {
    const blob = await exportDefenseChallengesCsv({
      defense_id: challengeDefenseId.value,
      challenger_id: challengeChallengerId.value,
    })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `defense_challenges_${exportDateLabel()}.csv`
    document.body.appendChild(a)
    a.click()
    a.remove()
    URL.revokeObjectURL(url)
  } catch (e) {
    ElMessage.error(`导出失败：${(e as Error).message}`)
  }
}

/** 偷取奖励格式：`100 金币`、`5 钻石`，多项用逗号分隔。 */
function rewardText(loot: Record<string, number> | undefined): string {
  if (!loot) return ''
  const label: Record<string, string> = { coin: '金币', gem: '钻石', energy: '体力', keys: '钥匙' }
  return Object.entries(loot)
    .map(([k, v]) => `${v} ${label[k] ?? k}`)
    .join('、')
}

/**
 * 防线值守（I-5）的关键设计：
 * 服务端**不跑战斗引擎**。挑战结果由客户端本地模拟后上报，
 * 服务端只做「快照没变 + 每日次数 + 资源守恒」的校验。
 *
 * 因此这个列表最该关注的不是胜负，而是：
 * 1. 快照哈希是否稳定（防线被偷改）
 * 2. 胜率是否异常（100% 或 0% 通常意味着伪造）
 */
const suspiciousRows = computed(() =>
  rows.value.filter((r) => {
    const w = r.wins
    const l = r.losses
    if (w + l < 3) return false
    return w / (w + l) > 0.98 || w / (w + l) < 0.02
  }),
)

function winRate(r: AdminDefenseView): string {
  const total2 = r.wins + r.losses
  if (total2 === 0) return '—'
  return `${((r.wins / total2) * 100).toFixed(1)}%`
}

function rateTone(r: AdminDefenseView): 'success' | 'info' | 'warning' | 'danger' {
  const w = r.wins
  const l = r.losses
  const t = w + l
  if (t === 0) return 'info'
  const rate = w / t
  if (rate > 0.98 || rate < 0.02) return 'danger'
  if (rate > 0.75 || rate < 0.25) return 'warning'
  return 'success'
}

/**
 * 护盾剩余时长（2026-11-01 新一轮第 81 轮）。
 * 无护盾显示「无」；已过期显示「已过期」；否则转「X 分钟 / X.X 小时 / X.X 天」。
 */
function shieldRemainText(r: AdminDefenseView): string {
  if (!r.shielded_until) return '无'
  const remain = new Date(r.shielded_until).getTime() - Date.now()
  if (remain <= 0) return '已过期'
  const mins = Math.floor(remain / 60000)
  if (mins < 60) return `${mins} 分钟`
  const hours = remain / 3600000
  if (hours < 24) return `${hours.toFixed(1)} 小时`
  return `${(hours / 24).toFixed(1)} 天`
}

function shieldTagType(r: AdminDefenseView): 'success' | 'info' | 'danger' {
  if (!r.shielded_until) return 'info'
  return isShieldActive(r.shielded_until) ? 'success' : 'danger'
}

const PAGE_SIZE = 50
const page = ref(1)

// 防线名/玩家昵称搜索 + owner_id 过滤（2026-10-31 新一轮第 19 轮）。
const keyword = ref('')
const ownerId = ref<number | undefined>(undefined)
// 护盾状态筛选（2026-11-01 新一轮第 100 轮）。
const shieldedFilter = ref<boolean | undefined>(undefined)

// 请求序号守卫（第 76 轮）：快速切换筛选时，丢弃旧筛选的慢响应，避免覆盖新结果。
let loadSeq = 0

async function load() {
  const seq = ++loadSeq
  loading.value = true
  loadError.value = ''
  try {
    const res = await fetchDefenses(PAGE_SIZE, (page.value - 1) * PAGE_SIZE, {
      keyword: keyword.value || undefined,
      owner_id: ownerId.value,
      shielded: shieldedFilter.value,
    })
    if (seq !== loadSeq) return
    rows.value = res.items
    total.value = res.total
    // R6：推荐接口锦上添花，未上线/失败都不影响防线列表。
    // 推荐响应写入前同样校验本轮序号：旧轮次的成功/失败都不得覆盖或清空最新卡片。
    let nextInsight: AiInsight | null = null
    try {
      nextInsight = insightFromRecommendation(await fetchAdminRecommendation('defenses'), aiInsight.value)
    } catch { nextInsight = null }
    if (seq !== loadSeq) return
    recInsight.value = nextInsight
  } catch (e) {
    if (seq !== loadSeq) return
    loadError.value = (e as Error).message
    ElMessage.error(`防线加载失败：${(e as Error).message}`)
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

/** R94：智能空态动作 —— 清空筛选并重载。 */
function resetFilters() {
  keyword.value = ''
  ownerId.value = undefined
  shieldedFilter.value = undefined
  page.value = 1
  load()
}

/**
 * 删除玩家防线（2026-10-31 实质优化第 26 轮）。
 * 违规防线名（侮辱/广告等）运营此前只能看到、无法处理。
 * 删除会连带该防线的挑战记录（CASCADE），需二次确认。
 */
async function onDeleteDefense(r: AdminDefenseView) {
  if (isReadonly.value || deleteInFlight.value.has(r.id)) return
  deleteInFlight.value.add(r.id)
  try {
    try {
      await ElMessageBox.confirm(
        `删除「${r.owner_name}」的防线「${r.name}」？该玩家将失去防线，相关挑战记录也会删除。`,
        '删除防线',
        { type: 'warning', confirmButtonText: '删除' },
      )
    } catch {
      return // 取消
    }
    try {
      await deleteDefense(r.id)
      ElMessage.success('防线已删除')
      // 删除的是当前页最后一条且不在第一页：先回退一页，避免重拉后停在已不存在的空页
      if (rows.value.length === 1 && page.value > 1) page.value -= 1
      await load()
    } catch (e) {
      ElMessage.error(`删除失败：${(e as Error).message}`)
    }
  } finally {
    deleteInFlight.value.delete(r.id)
  }
}

/**
 * `el-table` 插槽给出的行类型是 element-plus 内部的 `DefaultRow`，
 * 它不能直接传给形参是 `AdminDefenseView` 的函数（TS2345），
 * 所以在调用点集中断言一次（编译后被擦除，运行时行为不变）。
 *
 * ⚠️ 值得记一笔：这些调用此前**根本没有被类型检查**——
 * `components.d.ts` 不存在时 `el-table` 是未知组件、插槽行是 `any`，
 * 于是 22 处调用全部静默通过。也就是说「参数名拼错」这类错误在过去查不出来。
 */
const asRow = (r: unknown) => r as AdminDefenseView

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
</script>

<template>
  <div class="page">
    <PageSkeleton v-if="loading" />
    <div class="page-header">
      <div class="page-heading">
        <div class="page-title">防线值守</div>
      <p class="page-subtitle">查看防线快照与胜率异常，抽查可疑战报。</p>
      </div>
    </div>

    <el-alert
      v-if="suspiciousRows.length > 0"
      type="warning"
      show-icon
      :closable="false"
      :title="`${suspiciousRows.length} 条防线胜率异常（接近 100% 或 0%）`"
      description="正常防线在样本量足够时胜率应在中间区间。极端胜率通常意味着挑战结果是伪造上报的，建议抽查战报哈希。"
      style="margin-bottom: 12px"
    />

    <AiInsightCard :insight="aiInsight" :loading="loading" />

    <section class="section-kicker" aria-label="防线监控概览">
      <span class="section-kicker-cn">防线监控概览</span>
      <span class="section-kicker-en">Defense Monitor</span>
    </section>
    <div class="kpi-strip">
      <div class="kpi-main"><div class="kpi-label">防线总数</div><div class="kpi-value">{{ total }}</div></div>
      <div class="kpi-main"><div class="kpi-label">胜率异常防线</div><div class="kpi-value">{{ suspiciousRows.length }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">本页防线</div><div class="kpi-value">{{ rows.length }}</div></div>
      <div class="kpi-sub-card"><div class="kpi-label">需巡检</div><div class="kpi-value">{{ suspiciousRows.length > 0 ? '优先核查异常' : '暂无异常' }}</div></div>
    </div>
    <div class="filter-bar">
    <el-card shadow="never">
      <LoadErrorAlert :error="loadError" what="防线列表" @retry="load" />
      <div class="toolbar">
        <!-- 防线搜索（2026-10-31 新一轮第 19 轮） -->
        <el-input
          v-model="keyword"
          placeholder="按防线名 / 玩家昵称搜索"
          clearable
          style="width: 220px"
          @keyup.enter="((page = 1), load())"
          @clear="((page = 1), load())"
        />
        <el-input-number
          v-model="ownerId"
          :controls="false"
          placeholder="属主 ID"
          style="width: 120px"
        />
        <!-- 护盾状态筛选（2026-11-01 新一轮第 100 轮） -->
        <el-select
          v-model="shieldedFilter"
          placeholder="护盾状态"
          clearable
          style="width: 120px; margin-left: 8px"
          @change="((page = 1), load())"
        >
          <el-option label="有护盾" :value="true" />
          <el-option label="无护盾" :value="false" />
        </el-select>
        <el-button @click="((page = 1), load())">查询</el-button>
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
        <el-button @click="load">刷新</el-button>
        <el-button @click="openChallenges">挑战记录</el-button>
        <span class="toolbar-spacer" />
        <span class="result-count" aria-live="polite" role="status">共 {{ total }} 条防线</span>
      </div>

      <el-table :data="rows" size="small" stripe class="data-grid" style="font-variant-numeric: tabular-nums">
        <el-table-column label="ID" width="100">
          <!-- 复制防线 ID（2026-11-01 新一轮第 93 轮）：贴工单/追查 -->
          <template #default="{ row }">
            <span>{{ row.id }}</span>
            <el-button size="small" text type="primary" @click="copyDefenseId(row.id)">复制</el-button>
          </template>
        </el-table-column>
        <el-table-column prop="owner_id" label="属主 ID" width="80" />
        <el-table-column label="属主" min-width="120">
          <!-- 点击跳转用户详情（2026-11-01 新一轮第 50 轮）：
               防线违规（侮辱名/广告）需要核查玩家本体，从这里直达。 -->
          <template #default="{ row }">
            <el-button link
              v-if="row.owner_name"
              type="primary"
             
              @click="openUserDetail(row.owner_id)"
            >
              {{ row.owner_name }}
            </el-button>
            <span v-else class="muted">—</span>
          </template>
        </el-table-column>
        <el-table-column label="防线名" min-width="120">
          <template #default="{ row }">{{ row.name || '（未命名）' }}</template>
        </el-table-column>
        <el-table-column label="战力" width="90">
          <template #default="{ row }">{{ row.power }}</template>
        </el-table-column>
        <el-table-column label="元素覆盖" width="94">
          <template #default="{ row }">{{ row.element_coverage }}/5</template>
        </el-table-column>
        <el-table-column label="专精已点" width="94">
          <template #default="{ row }">{{ row.mastery_done }}</template>
        </el-table-column>
        <el-table-column label="战绩" width="110">
          <template #default="{ row }">
            {{ row.wins }} 胜 / {{ row.losses }} 负
          </template>
        </el-table-column>
        <el-table-column label="胜率" width="90">
          <template #default="{ row }">
            <el-tag :type="rateTone(asRow(row))" size="small">{{ winRate(asRow(row)) }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="护盾剩余" width="120">
          <!-- 2026-11-01 新一轮第 81 轮：显示剩余时长而非绝对时间，
               运营一眼看出哪些防线在护盾期、何时失效。 -->
          <template #default="{ row }">
            <el-tag :type="shieldTagType(asRow(row))" size="small">
              {{ shieldRemainText(asRow(row)) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="快照哈希" min-width="150">
          <template #default="{ row }">
            <code class="hash">{{ row.snapshot_hash ? row.snapshot_hash.slice(0, 16) + '…' : '—' }}</code>
          </template>
        </el-table-column>
        <el-table-column label="更新时间" width="155">
          <template #default="{ row }">{{ fmtTime(row.updated_at) }}</template>
        </el-table-column>
        <!-- 删除（2026-10-31 实质优化第 26 轮） -->
        <el-table-column label="操作" width="70" fixed="right">
          <template #default="{ row }">
            <el-button
              v-if="!isReadonly"
              size="small"
              text
              type="danger"
              :disabled="deleteInFlight.has(asRow(row).id)"
              @click="onDeleteDefense(asRow(row))"
            >删除</el-button>
          </template>
        </el-table-column>
        <template #empty>
          <div class="empty-state" role="status">
            <div class="empty-state-glyph" aria-hidden="true">◇</div>
            <div class="empty-state-title">{{ emptyText }}</div>
            <p class="empty-state-reason">当前筛选条件下没有防线；可清空筛选或刷新后重试。</p>
            <el-button class="empty-state-action" size="small" @click="resetFilters">清空筛选</el-button>
          </div>
        </template>
</el-table>
    </el-card>
    </div>

    <!-- 防线挑战记录（2026-10-31 新一轮第 30 轮） -->
    <el-dialog v-model="challengeVisible" title="防线挑战记录" width="760px">
      <div class="row-wrap mb-1">
        <el-input-number
          v-model="challengeDefenseId"
          :controls="false"
          placeholder="防线 ID"
          style="width: 120px"
        />
        <el-input-number
          v-model="challengeChallengerId"
          :controls="false"
          placeholder="挑战者 ID"
          style="width: 130px"
        />
        <el-button @click="applyChallengeFilter">查询</el-button>
        <el-button @click="onExportChallengesCsv">导出 CSV</el-button>
      </div>
      <LoadErrorAlert :error="challengeLoadError" what="挑战记录" @retry="loadChallenges" />
      <el-table :data="challenges" size="small" stripe max-height="480">
        <el-table-column label="ID" width="100">
          <!-- 复制挑战记录 ID（2026-11-01 新一轮第 99 轮）：贴工单 -->
          <template #default="{ row }">
            <span>{{ row.id }}</span>
            <el-button size="small" text type="primary" @click="copyChallengeId(row.id)">复制</el-button>
          </template>
        </el-table-column>
        <el-table-column prop="defense_id" label="防线 ID" width="80" />
        <el-table-column prop="defense_name" label="防线名" min-width="100" />
        <el-table-column label="挑战者" min-width="110">
          <!-- 点击跳转用户详情（2026-11-01 新一轮第 65 轮）：
               挑战者反复攻击/偷取异常时，从这里直达玩家本体。 -->
          <template #default="{ row }">
            <el-button link
              v-if="row.challenger_nickname"
              type="primary"
             
              @click="openUserDetail(row.challenger_id)"
            >
              {{ row.challenger_nickname }}
            </el-button>
            <span v-else class="muted">—</span>
          </template>
        </el-table-column>
        <el-table-column prop="challenger_id" label="挑战者 ID" width="90" />
        <el-table-column label="结果" width="80">
          <template #default="{ row }">
            <el-tag :type="row.won ? 'danger' : 'success'" size="small">
              {{ row.won ? '挑战成功' : '防守成功' }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column label="偷取" min-width="120">
          <template #default="{ row }">{{ rewardText(row.loot) }}</template>
        </el-table-column>
        <el-table-column label="时间" width="155">
          <template #default="{ row }">{{ fmtTime(row.created_at) }}</template>
        </el-table-column>
        <template #empty>
          <el-empty description="暂无挑战记录" :image-size="60" />
        </template>
      </el-table>
      <el-pagination
        v-if="challengeTotal > 50"
        v-model:current-page="challengePage"
        :page-size="50"
        :total="cappedTotal(challengeTotal, 50)"
        layout="prev, pager, next, total"
        size="small"
        background
        @current-change="loadChallenges"
      />
      <OffsetCapHint :total="challengeTotal" :page-size="50" />
    </el-dialog>
  </div>
</template>

<style scoped>
/* 页内特有样式；toolbar / muted / hash 已收敛到 styles/main.css */
</style>
