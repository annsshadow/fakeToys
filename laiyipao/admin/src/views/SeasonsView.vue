<script setup lang="ts">
/**
 * 赛季管理（t376）：接通 GET/PUT /admin/seasons。
 *
 * ## 这个页面做什么
 *
 * 列出全部赛季（含未启用），支持启停与改期。两者都是**写操作**：
 * readonly 账号只读不写（操作列整列不渲染），写按钮带 Popconfirm 二次确认。
 *
 * ## 日期口径
 *
 * 服务端 `starts_on`/`ends_on` 是 time.Time 经 JSON 序列化出的 RFC3339 串，
 * 但语义是 Asia/Shanghai 业务日（DATE）。这里只截 `YYYY-MM-DD` 前 10 位显示，
 * 不经过本地时区转换 —— 否则 UTC 浏览器会把当天挪到前一天。改期提交时也
 * 只回传 `YYYY-MM-DD`，由服务端按业务时区解释。
 *
 * ## 400 不是「操作成功」
 *
 * 启用第二个赛季会被服务端唯一部分索引拒绝并翻成 400。这类错误必须原样
 * 展示（如「已存在另一个启用赛季，请先停用它」），绝不能误标成功。
 */
import PageSkeleton from '@/components/PageSkeleton.vue'
import LoadErrorAlert from '@/components/LoadErrorAlert.vue'
import { onActivated, onMounted, ref } from 'vue'
import { ElMessage } from 'element-plus'
import {
  fetchSeasons,
  updateSeason,
  type SeasonPatch,
  type SeasonView,
} from '@/api'
import { useAdminRole } from '@/utils/adminRole'

const { isReadonly } = useAdminRole()

const emptyText = '还没有赛季'
const loading = ref(false)
// 三态：失败时保留旧数据，错误条常驻可重试。
const loadError = ref('')
const savingId = ref<number | null>(null)
const rows = ref<SeasonView[]>([])

/** el-table 的 slot row 是宽泛的 DefaultRow；这里是已知形状的断言。 */
const asRow = (r: unknown) => r as SeasonView

/** time.Time 序列化成 RFC3339；只取日期段，避免本地时区把业务日挪一天。 */
function dayText(rfc3339: string): string {
  return rfc3339 ? rfc3339.slice(0, 10) : '—'
}

async function load() {
  loading.value = true
  loadError.value = ''
  try {
    const res = await fetchSeasons()
    rows.value = Array.isArray(res.items) ? res.items : []
  } catch (e) {
    loadError.value = (e as Error).message
    ElMessage.error(`赛季加载失败：${(e as Error).message}`)
  } finally {
    loading.value = false
  }
}

/** 每行的改期草稿：starts_on / ends_on 都是 YYYY-MM-DD。 */
interface Draft {
  starts_on: string
  ends_on: string
}
const drafts = ref<Record<number, Draft>>({})
function draftFor(row: SeasonView): Draft {
  if (!drafts.value[row.id]) {
    drafts.value[row.id] = { starts_on: dayText(row.starts_on), ends_on: dayText(row.ends_on) }
  }
  return drafts.value[row.id]!
}

/**
 * t54：YYYY-MM-DD 是定宽字符串，字典序等同于日期先后。
 * 服务端只接受 ends_on >= starts_on；这里在提交前拦截，减少无效请求与来回试错，
 * 不替代服务端的最终校验（并发改期仍由服务端 400 兜底）。
 */
function dateOrderError(d: Draft): string {
  if (!d.starts_on || !d.ends_on) return ''
  if (d.starts_on > d.ends_on) {
    return `结束日 ${d.ends_on} 不能早于开始日 ${d.starts_on}，请调整后再保存`
  }
  return ''
}

/** 启停：Popconfirm 已二次确认，这里直接提交 enabled 布尔值。 */
async function toggleEnabled(row: SeasonView) {
  if (isReadonly.value) return
  await applyPatch(row, { enabled: !row.enabled }, row.enabled ? '已停用赛季' : '已启用赛季')
}

/** 改期：提交 YYYY-MM-DD 草稿；空值不提交。 */
async function saveDates(row: SeasonView) {
  if (isReadonly.value) return
  const d = draftFor(row)
  if (!d.starts_on || !d.ends_on) {
    ElMessage.error('开始日期和结束日期都要填')
    return
  }
  const orderError = dateOrderError(d)
  if (orderError) {
    ElMessage.error(orderError)
    return
  }
  await applyPatch(
    row,
    { starts_on: d.starts_on, ends_on: d.ends_on },
    '赛季日期已更新',
  )
}

/** 统一写路径：失败弹可读错误（含 400 冲突），绝不误标成功；成功重拉整页。 */
async function applyPatch(row: SeasonView, patch: SeasonPatch, okText: string) {
  // t13：两个调用方都判过 readonly，但真正的写边界在这里。
  // 把守卫收口到 applyPatch，未来新增入口/程序化触发也不会漏。
  if (isReadonly.value) return
  savingId.value = row.id
  try {
    await updateSeason(row.id, patch)
    ElMessage.success(okText)
    await load()
  } catch (e) {
    // 400（「已存在另一个启用赛季，请先停用它」等）原样透出，不覆盖成成功。
    ElMessage.error(`操作失败：${(e as Error).message}`)
  } finally {
    savingId.value = null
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
        <div class="page-title">赛季管理</div>
        <p class="page-subtitle">
          赛季按 Asia/Shanghai 业务日生效；同一时间只允许一个赛季启用。
          启用第二个赛季会被引擎拒绝，请先停用当前赛季。
        </p>
      </div>
    </div>

    <div class="filter-bar">
      <el-button type="primary" :loading="loading" @click="load">刷新</el-button>
      <span class="result-count" aria-live="polite" role="status">
        共 {{ rows.length }} 个赛季
      </span>
    </div>

    <LoadErrorAlert :error="loadError" what="赛季数据" @retry="load" />

    <el-table :data="rows" size="small" stripe class="data-grid">
      <el-table-column prop="id" label="ID" width="80" />
      <el-table-column prop="code" label="代码" width="150" />
      <el-table-column prop="name" label="名称" min-width="140" />
      <el-table-column label="开始日" width="130">
        <template #default="{ row }">{{ dayText(asRow(row).starts_on) }}</template>
      </el-table-column>
      <el-table-column label="结束日" width="130">
        <template #default="{ row }">{{ dayText(asRow(row).ends_on) }}</template>
      </el-table-column>
      <el-table-column label="状态" width="100">
        <template #default="{ row }">
          <el-tag :type="row.enabled ? 'success' : 'info'" size="small" effect="plain">
            {{ row.enabled ? '启用中' : '已停用' }}
          </el-tag>
        </template>
      </el-table-column>
      <el-table-column v-if="!isReadonly" label="操作" min-width="320">
        <template #default="{ row }">
          <div class="row-actions">
            <el-date-picker
              v-model="draftFor(asRow(row)).starts_on"
              type="date"
              value-format="YYYY-MM-DD"
              placeholder="开始日"
              size="small"
              class="date-input"
            />
            <el-date-picker
              v-model="draftFor(asRow(row)).ends_on"
              type="date"
              value-format="YYYY-MM-DD"
              placeholder="结束日"
              size="small"
              class="date-input"
            />
            <div v-if="dateOrderError(draftFor(asRow(row)))" class="date-order-error" role="alert">
              {{ dateOrderError(draftFor(asRow(row))) }}
            </div>
            <el-button
              size="small"
              :loading="savingId === row.id"
              @click="saveDates(asRow(row))"
            >保存日期</el-button>
            <el-popconfirm
              :title="`确定${row.enabled ? '停用' : '启用'}赛季「${row.name}」吗？`"
              confirm-button-text="确定"
              cancel-button-text="取消"
              @confirm="toggleEnabled(asRow(row))"
            >
              <template #reference>
                <el-button
                  size="small"
                  :type="row.enabled ? 'warning' : 'success'"
                  :loading="savingId === row.id"
                >{{ row.enabled ? '停用' : '启用' }}</el-button>
              </template>
            </el-popconfirm>
          </div>
        </template>
      </el-table-column>
      <template #empty>
        <div class="empty-state" role="status">
          <div class="empty-state-glyph" aria-hidden="true">◇</div>
          <div class="empty-state-title">{{ emptyText }}</div>
          <p class="empty-state-reason">
            赛季框架就绪后，这里会列出全部赛季；也可点刷新重试。
          </p>
          <el-button class="empty-state-action" size="small" @click="load">重新加载</el-button>
        </div>
      </template>
    </el-table>
  </div>
</template>

<style scoped>
.row-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.date-input {
  width: 130px;
}

.date-order-error {
  flex-basis: 100%;
  color: var(--el-color-danger);
  font-size: 12px;
}
</style>
