<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { orgApi } from '@/services'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { createLatestGate } from '@/utils/latest'
import { describeLoadError, listState, loadList } from '@/utils/loadList'
import { formatDateTime } from '@/utils/datetime'

const keyword = ref('')
const rows = ref<Record<string, unknown>[]>([])
const loading = ref(false)
const loaded = ref(false)
const loadError = ref('')
const personDetailGate = createLatestGate()
const unitPeopleGate = createLatestGate()
const listView = computed(() =>
  listState({ loading: loading.value, loaded: loaded.value, count: rows.value.length, error: loadError.value }),
)

function nameOf(row: Record<string, unknown>): string {
  for (const k of ['name', 'displayName']) {
    const v = row[k]
    if (typeof v === 'string' && v) return v
  }
  return '未知成员'
}
function subOf(row: Record<string, unknown>): string {
  const parts: string[] = []
  for (const k of ['mobile', 'email', 'job']) {
    const v = row[k]
    if (typeof v === 'string' && v) parts.push(v)
  }
  return parts.join(' · ')
}

async function search() {
  loading.value = true
  loadError.value = ''
  const result = await loadList<Record<string, unknown>>(() => orgApi.personSearch(keyword.value.trim() || undefined), {
    previousRows: rows.value,
    label: '联系人加载失败',
  })
  rows.value = result.rows
  if (!result.ok) loadError.value = result.error
  loading.value = false
  loaded.value = true
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  if (!loaded.value) search()
})

function doSearch() {
  void search()
}

// ── 阶段 G / F1：通讯录增强（单位 / 群组维度 + 人员身份/角色）──
type Mode = 'person' | 'unit' | 'group'
const mode = ref<Mode>('person')
const units = ref<Record<string, unknown>[]>([])
const groups = ref<Record<string, unknown>[]>([])
const orgLoading = ref(false)
const orgError = ref('')
const detail = ref<Record<string, unknown> | null>(null)
const detailError = ref('')
const identities = ref<Record<string, unknown>[]>([])
const roles = ref<Record<string, unknown>[]>([])
const detailLoading = ref(false)
const orgView = computed(() =>
  listState({
    loading: orgLoading.value,
    loaded: true,
    count: (mode.value === 'unit' ? units.value : groups.value).length,
    error: orgError.value,
  }),
)

async function loadOrg(): Promise<void> {
  const isUnit = mode.value === 'unit'
  orgLoading.value = true
  orgError.value = ''
  const result = await loadList<Record<string, unknown>>(() => (isUnit ? orgApi.unitList() : orgApi.groupList()), {
    previousRows: isUnit ? units.value : groups.value,
    label: isUnit ? '单位加载失败' : '群组加载失败',
  })
  if (isUnit) units.value = result.rows
  else groups.value = result.rows
  if (!result.ok) orgError.value = result.error
  orgLoading.value = false
}

function switchMode(next: Mode): void {
  if (mode.value === next) return
  mode.value = next
  orgError.value = ''
  if (next !== 'person') void loadOrg()
}

/** 打开人员详情：并行取身份与角色（任一失败不影响另一）。 */
async function openPerson(row: Record<string, unknown>): Promise<void> {
  const flag = typeof row.flag === 'string' ? row.flag : (typeof row.id === 'string' ? row.id : '')
  const token = personDetailGate.begin()
  detail.value = row
  detailError.value = ''
  identities.value = []
  roles.value = []
  if (!flag) {
    detailLoading.value = false
    return
  }
  detailLoading.value = true
  try {
    const [ids, rls] = await Promise.allSettled([orgApi.personIdentities(flag), orgApi.personRoles(flag)])
    if (!personDetailGate.isLatest(token)) return
    if (ids.status === 'fulfilled') identities.value = (ids.value.data ?? []) as Record<string, unknown>[]
    if (rls.status === 'fulfilled') roles.value = (rls.value.data ?? []) as Record<string, unknown>[]
    const failed = ids.status === 'rejected' ? ids.reason : rls.status === 'rejected' ? rls.reason : null
    if (failed) detailError.value = describeLoadError('身份与角色加载失败', failed)
  } finally {
    if (personDetailGate.isLatest(token)) detailLoading.value = false
  }
}

function orgNameOf(row: Record<string, unknown>): string {
  return String(row.name ?? row.id ?? '未命名')
}

// ── 十类功能2：按单位查人员（直查/嵌套两个真实对象查询）─────────────────
const unitPeople = ref<Record<string, unknown>[]>([])
const unitPeopleName = ref('')
const unitPeopleLoading = ref(false)
const unitPeopleError = ref('')
const unitPeopleTarget = ref<Record<string, unknown> | null>(null)

async function openUnit(row: Record<string, unknown>): Promise<void> {
  const unit = String(row.id ?? row.name ?? '')
  if (!unit) return
  const token = unitPeopleGate.begin()
  unitPeopleName.value = orgNameOf(row)
  unitPeopleTarget.value = row
  unitPeopleError.value = ''
  unitPeople.value = []
  unitPeopleLoading.value = true
  const result = await loadList<Record<string, unknown>>(
    async () => {
      const direct = await orgApi.personByUnitDirect([unit])
      if ((direct.data ?? []).length > 0) return direct
      return orgApi.personByUnitNested([unit])
    },
    { label: '单位人员加载失败' },
  )
  if (!unitPeopleGate.isLatest(token)) return
  unitPeople.value = result.rows
  if (!result.ok) unitPeopleError.value = result.error
  unitPeopleLoading.value = false
}

function closeUnitPeople(): void {
  unitPeople.value = []
  unitPeopleName.value = ''
  unitPeopleError.value = ''
  unitPeopleTarget.value = null
}

/**
 * 单位行副标题：用后端真实 level 拼层级文案（0 = 顶级），不拿 id 充当副标题。
 * 缺失或非法 level 一律回落「—」，绝不回落 id。
 */
function unitLevelText(row: Record<string, unknown>): string {
  const raw = row.level
  const level = typeof raw === 'number' ? raw : typeof raw === 'string' && raw.trim() !== '' ? Number(raw) : Number.NaN
  if (!Number.isFinite(level) || level < 0) return '—'
  if (level === 0) return '顶级单位'
  return `第 ${level} 级单位`
}

/**
 * 群组行副标题：用后端真实 createTime 经统一时间格式化输出到分钟；缺失回落「—」，绝不回落 id。
 */
function groupCreatedText(row: Record<string, unknown>): string {
  const raw = row.createTime
  const text = typeof raw === 'string' ? raw.trim() : ''
  if (!text) return '—'
  return formatDateTime(text) || '—'
}

</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">组织</view>
      <view class="o2-title">通讯录</view>
      <view class="o2-subtitle">按人员 / 单位 / 群组筛选，选择后查看真实详情</view>
    </view>

    <view class="search-section" role="region" aria-label="查找与切换">
      <view class="o2-searchbar">
        <input
          v-model="keyword"
          type="text"
          placeholder="搜索姓名 / 手机号 / 邮箱"
          aria-label="通讯录搜索关键词"
          confirm-type="search"
          @confirm="doSearch"
        />
        <button class="o2-cta-btn" :disabled="loading" @tap="doSearch">搜索</button>
      </view>
      <view class="o2-tabs" role="tablist" aria-label="通讯录筛选维度">
        <view class="o2-tab" :class="{ 'is-active': mode === 'person' }" role="tab" :aria-selected="mode === 'person'" tabindex="0" aria-label="人员" @tap="switchMode('person')" @keydown.enter="switchMode('person')" @keydown.space.prevent="switchMode('person')">人员</view>
        <view class="o2-tab" :class="{ 'is-active': mode === 'unit' }" role="tab" :aria-selected="mode === 'unit'" tabindex="0" aria-label="单位" @tap="switchMode('unit')" @keydown.enter="switchMode('unit')" @keydown.space.prevent="switchMode('unit')">单位</view>
        <view class="o2-tab" :class="{ 'is-active': mode === 'group' }" role="tab" :aria-selected="mode === 'group'" tabindex="0" aria-label="群组" @tap="switchMode('group')" @keydown.enter="switchMode('group')" @keydown.space.prevent="switchMode('group')">群组</view>
      </view>
    </view>

    <view class="roster-section" role="region" aria-label="名册列表">
      <template v-if="mode === 'person'">
        <view v-if="listView === 'loading'" class="ai-skeleton-list" aria-hidden="true">
          <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
        </view>
        <view v-else-if="listView === 'error'" class="o2-empty-guide">
          <text class="o2-error-banner">{{ loadError }}</text>
          <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载联系人" @tap="search()" @keydown.enter="search()" @keydown.space.prevent="search()">重试</view>
        </view>
        <view v-else-if="listView === 'empty'" class="o2-empty-guide">
          <text>{{ keyword ? '未找到相关人员' : '暂无联系人' }}</text>
          <text class="o2-empty-hint">来源：通讯录人员名册</text>
        </view>
        <view v-else class="o2-list">
          <view v-for="(row, i) in rows" :key="i" class="o2-list-row is-actionable" role="button" tabindex="0" :aria-label="'查看 ' + nameOf(row) + ' 详情'" @tap="openPerson(row)" @keydown.enter="openPerson(row)" @keydown.space.prevent="openPerson(row)">
            <view class="o2-row-main"><text class="o2-row-title">{{ nameOf(row) }}</text></view>
            <text class="o2-row-meta">{{ subOf(row) || '—' }}</text>
          </view>
        </view>
      </template>
      <template v-else>
        <view v-if="orgView === 'loading'" class="ai-skeleton-list" aria-hidden="true">
          <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
        </view>
        <view v-else-if="orgView === 'error'" class="o2-empty-guide">
          <text class="o2-error-banner">{{ orgError }}</text>
          <view class="o2-retry" role="button" tabindex="0" :aria-label="mode === 'unit' ? '重试加载单位' : '重试加载群组'" @tap="loadOrg()" @keydown.enter="loadOrg()" @keydown.space.prevent="loadOrg()">重试</view>
        </view>
        <view v-else-if="orgView === 'empty'" class="o2-empty-guide">
          <text>{{ mode === 'unit' ? '暂无单位' : '暂无群组' }}</text>
        </view>
        <view v-else class="o2-list">
          <view v-for="(o, i) in mode === 'unit' ? units : groups" :key="i" class="o2-list-row is-actionable" role="button" tabindex="0" :aria-label="mode === 'unit' ? '查看 ' + orgNameOf(o) + ' 人员' : orgNameOf(o)" @tap="mode === 'unit' ? openUnit(o) : undefined" @keydown.enter="mode === 'unit' ? openUnit(o) : undefined" @keydown.space.prevent="mode === 'unit' ? openUnit(o) : undefined">
            <view class="o2-row-main">
              <text class="o2-row-title">{{ orgNameOf(o) }}</text>
              <text v-if="mode === 'unit'" class="o2-cta-link">查看人员</text>
            </view>
            <text class="o2-row-meta">{{ mode === 'unit' ? unitLevelText(o) : groupCreatedText(o) }}</text>
          </view>
        </view>
      </template>
    </view>

    <!-- 单一详情：人员详情打开时隐藏单位人员面板，避免双层叠放 -->
    <view class="detail-section" role="region" aria-label="详情">
      <view v-if="unitPeopleName && !detail" class="o2-detail-sheet">
        <view class="o2-detail-head">
          <text class="o2-detail-title">{{ unitPeopleName }} · 人员</text>
          <text class="detail-close" role="button" tabindex="0" aria-label="关闭单位人员详情" @tap="closeUnitPeople" @keydown.enter="closeUnitPeople" @keydown.space.prevent="closeUnitPeople">关闭</text>
        </view>
        <view v-if="unitPeopleLoading" class="ai-skeleton-list" aria-hidden="true">
          <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
        </view>
        <view v-else-if="unitPeople.length === 0 && unitPeopleError" class="o2-empty-guide">
          <text class="o2-error-banner">{{ unitPeopleError }}</text>
          <view v-if="unitPeopleTarget" class="o2-retry" role="button" tabindex="0" aria-label="重试加载单位人员" @tap="openUnit(unitPeopleTarget)" @keydown.enter="openUnit(unitPeopleTarget)" @keydown.space.prevent="openUnit(unitPeopleTarget)">重试</view>
        </view>
        <view v-else-if="unitPeople.length === 0" class="o2-empty-guide">
          <text>该单位暂无人员</text>
        </view>
        <view v-else class="o2-list">
          <view v-for="(p, i) in unitPeople" :key="i" class="o2-list-row is-actionable" role="button" tabindex="0" :aria-label="'查看 ' + nameOf(p) + ' 详情'" @tap="openPerson(p)" @keydown.enter="openPerson(p)" @keydown.space.prevent="openPerson(p)">
            <view class="o2-row-main"><text class="o2-row-title">{{ nameOf(p) }}</text></view>
            <text class="o2-row-meta">{{ subOf(p) || '—' }}</text>
          </view>
        </view>
      </view>

      <view v-if="detail" class="o2-detail-sheet">
        <view class="o2-detail-head">
          <text class="o2-detail-title">{{ nameOf(detail) }}</text>
          <text class="detail-close" role="button" tabindex="0" aria-label="关闭人员详情" @tap="detail = null" @keydown.enter="detail = null" @keydown.space.prevent="detail = null">关闭</text>
        </view>
        <view class="o2-kv"><view class="o2-kv-row"><text class="k">联系方式</text><text class="v">{{ subOf(detail) || '—' }}</text></view></view>
        <view v-if="detailLoading" class="ai-skeleton-list" aria-hidden="true">
          <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
        </view>
        <template v-else>
          <view v-if="detailError" class="o2-error-banner">
            <text>{{ detailError }}</text>
            <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载人员详情" @tap="openPerson(detail)" @keydown.enter="openPerson(detail)" @keydown.space.prevent="openPerson(detail)">重试</view>
          </view>
          <view class="detail-sec">
            <text class="detail-label">身份（{{ identities.length }}）</text>
            <view v-if="identities.length === 0" class="detail-empty">—</view>
            <view v-for="(x, i) in identities" :key="i" class="detail-item">{{ orgNameOf(x) }}</view>
          </view>
          <view class="detail-sec">
            <text class="detail-label">角色（{{ roles.length }}）</text>
            <view v-if="roles.length === 0" class="detail-empty">—</view>
            <view v-for="(x, i) in roles" :key="i" class="detail-item">{{ orgNameOf(x) }}</view>
          </view>
        </template>
      </view>
    </view>
  </view>
</template>

<style scoped>
/* R17：通讯录三分区 IA（查找筛选 → 名册列表 → 详情），详情互斥单显 */
.page { min-height: 100vh; padding: var(--space-page-gutter); box-sizing: border-box; background: var(--color-bg-page); }
.search-section, .roster-section, .detail-section { margin-bottom: var(--space-4); }
.o2-list { display: flex; flex-direction: column; gap: var(--space-3); }
.detail-close { min-height: var(--touch-target-min); display: inline-flex; align-items: center; padding: 0 var(--space-3); font-size: var(--font-size-sm); color: var(--brand); }
.detail-sec { margin-top: var(--space-3); }
.detail-label { font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); color: var(--ink); }
.detail-item { font-size: var(--font-size-sm); color: var(--ink-secondary); padding: var(--space-1) 0; }
.detail-empty { font-size: var(--font-size-sm); color: var(--ink-tertiary); padding: var(--space-1) 0; }
</style>
