<script setup lang="ts">
/**
 * 留存 cohort（C13 埋点的首访队列 D1/D7）。
 *
 * ## 这个页面读什么
 *
 * `GET /api/v1/admin/retention?from&to`：按首访日（Asia/Shanghai 业务日）分 cohort，
 * 返回 users / d1 / d7 与 d1Ready / d7Ready。
 *
 * ## 为什么必须区分「未就绪」与 0
 *
 * 首访日 + n 还没过去时，服务端把 Dn 记 0 并置 Ready=false。
 * 直接显示 0 会被读成「这批用户一个都没留下」—— 那是对新 cohort 的误判。
 * 所以未就绪一律显示「未就绪」。
 *
 * ## 只读
 *
 * 这是纯读页，不挂任何写守卫（readonly 账号也可以看）。
 */
import PageSkeleton from '@/components/PageSkeleton.vue'
import LoadErrorAlert from '@/components/LoadErrorAlert.vue'
import { computed, onActivated, onMounted, ref } from 'vue'
import { ElMessage } from 'element-plus'
import { fetchRetention, type RetentionCohortView } from '@/api'

const emptyText = '没有留存数据'
const loading = ref(false)
// 三态：失败时保留旧数据，错误条常驻可重试。
const loadError = ref('')
const rows = ref<RetentionCohortView[]>([])

/** 业务日（Asia/Shanghai）的 YYYY-MM-DD。 */
function businessToday(): string {
  // en-CA 的日期格式恰好是 YYYY-MM-DD。
  return new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Shanghai' }).format(new Date())
}

/** 在 YYYY-MM-DD 上加天数（按纯日期算，不经过本地时区）。 */
function addDays(ymd: string, delta: number): string {
  const [y, m, d] = ymd.split('-').map(Number)
  return new Date(Date.UTC(y! , m! - 1, d! + delta)).toISOString().slice(0, 10)
}

/** 默认最近 14 天（含今天）。 */
function defaultRange(): [string, string] {
  const today = businessToday()
  return [addDays(today, -13), today]
}

const range = ref<[string, string]>(defaultRange())

/** 未就绪的 Dn 显示「未就绪」而不是 0。 */
function dnText(value: number, ready: boolean): string {
  return ready ? String(value) : '未就绪'
}

const totalUsers = computed(() => rows.value.reduce((sum, r) => sum + r.users, 0))

async function load() {
  loading.value = true
  loadError.value = ''
  try {
    const [from, to] = range.value
    rows.value = await fetchRetention({ from, to })
  } catch (e) {
    loadError.value = (e as Error).message
    ElMessage.error(`留存加载失败：${(e as Error).message}`)
  } finally {
    loading.value = false
  }
}

onMounted(load)

// 与其它列表页一致：keep-alive 下切回来刷新，但首次进入不重复请求。
let activatedOnce = false
onActivated(() => {
  if (!activatedOnce) {
    activatedOnce = true
    return
  }
  void load()
})
</script>

<template>
  <div class="page">
    <PageSkeleton v-if="loading && rows.length === 0" />
    <div class="page-header">
      <div class="page-heading">
        <div class="page-title">留存 cohort</div>
        <p class="page-subtitle">
          按首访日（Asia/Shanghai 业务日）分组的 D1/D7 留存。分母是该 cohort 的用户数；
          未就绪表示首访日 + n 还没到，不是 0 留存。
        </p>
      </div>
    </div>

    <div class="filter-bar">
      <el-date-picker
        v-model="range"
        type="daterange"
        value-format="YYYY-MM-DD"
        start-placeholder="开始日期"
        end-placeholder="结束日期"
        :clearable="false"
        range-separator="至"
      />
      <el-button type="primary" :loading="loading" @click="load">查询</el-button>
      <span class="result-count" aria-live="polite" role="status">
        共 {{ rows.length }} 个 cohort · {{ totalUsers }} 名首访用户
      </span>
    </div>

    <LoadErrorAlert :error="loadError" what="留存数据" @retry="load" />

    <el-table
      :data="rows"
      size="small"
      stripe
      class="data-grid"
      style="font-variant-numeric: tabular-nums"
    >
      <el-table-column prop="firstDay" label="首访日" width="130" />
      <el-table-column prop="users" label="用户数" width="110" />
      <el-table-column label="D1" width="120">
        <template #default="{ row }">
          <span :class="{ 'not-ready': !row.d1Ready }">{{ dnText(row.d1, row.d1Ready) }}</span>
        </template>
      </el-table-column>
      <el-table-column label="D7" width="120">
        <template #default="{ row }">
          <span :class="{ 'not-ready': !row.d7Ready }">{{ dnText(row.d7, row.d7Ready) }}</span>
        </template>
      </el-table-column>
      <template #empty>
        <div class="empty-state" role="status">
          <div class="empty-state-glyph" aria-hidden="true">◇</div>
          <div class="empty-state-title">{{ emptyText }}</div>
          <p class="empty-state-reason">
            该时间窗内没有任何埋点事件；换一个范围，或确认客户端是否在上报。
          </p>
          <el-button class="empty-state-action" size="small" @click="load">重新加载</el-button>
        </div>
      </template>
    </el-table>
  </div>
</template>

<style scoped>
.not-ready {
  color: var(--lyp-muted, #8b949e);
  font-style: italic;
}
</style>
