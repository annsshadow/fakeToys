<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { messageApi, orgApi } from '@/services'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { createLatestGate } from '@/utils/latest'
import { describeLoadError, listState, loadList } from '@/utils/loadList'

const keyword = ref('')
const rows = ref<Record<string, unknown>[]>([])
const loading = ref(false)
const loaded = ref(false)
const loadError = ref('')
const busyId = ref('')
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

/** 发起单聊：创建一条 type=single 会话（名字取对方姓名），随即进入聊天页。 */
async function startChat(row: Record<string, unknown>): Promise<void> {
  const flag = typeof row.flag === 'string' ? row.flag : (typeof row.id === 'string' ? row.id : '')
  if (!flag || busyId.value) return
  const name = nameOf(row)
  busyId.value = flag
  uni.showLoading({ title: '发起会话…' })
  try {
    const resp = await messageApi.startConversation(name)
    const id = String(resp.data?.id ?? '')
    if (!id) throw new Error('后端未返回会话 ID')
    uni.hideLoading()
    uni.navigateTo({ url: `/pages/chat/chat?id=${encodeURIComponent(id)}&name=${encodeURIComponent(name)}` })
  } catch (e) {
    uni.hideLoading()
    uni.showToast({ title: e instanceof Error ? e.message : '发起会话失败', icon: 'none' })
  } finally {
    busyId.value = ''
  }
}
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="search-section" role="region" aria-label="查找与切换">
    <view class="search">
      <input
        v-model="keyword"
        class="input"
        type="text"
        placeholder="搜索姓名 / 手机号 / 邮箱"
        aria-label="通讯录搜索关键词"
        confirm-type="search"
        @confirm="doSearch"
      />
      <button class="go ai-brand-fill" size="mini" type="primary" :disabled="loading" @tap="doSearch">
        搜索
      </button>
    </view>

    <view class="modes">
      <view class="mode" :class="{ on: mode === 'person' }" role="button" tabindex="0" aria-label="人员" @tap="switchMode('person')" @keydown.enter="switchMode('person')" @keydown.space.prevent="switchMode('person')">人员</view>
      <view class="mode" :class="{ on: mode === 'unit' }" role="button" tabindex="0" aria-label="单位" @tap="switchMode('unit')" @keydown.enter="switchMode('unit')" @keydown.space.prevent="switchMode('unit')">单位</view>
      <view class="mode" :class="{ on: mode === 'group' }" role="button" tabindex="0" aria-label="群组" @tap="switchMode('group')" @keydown.enter="switchMode('group')" @keydown.space.prevent="switchMode('group')">群组</view>
    </view>
    </view>

    <view class="roster-section" role="region" aria-label="名册列表">
    <template v-if="mode === 'person'">
      <view v-if="listView === 'loading'" class="skeleton" aria-hidden="true">
        <view v-for="i in 5" :key="i" class="o2-skeleton skeleton-row"></view>
      </view>
      <view v-else-if="listView === 'error'" class="tip tip-error">
        <view class="error-text">{{ loadError }}</view>
        <view class="retry-btn" role="button" tabindex="0" aria-label="重试加载联系人" @tap="search()" @keydown.enter="search()" @keydown.space.prevent="search()">重试</view>
      </view>
      <view v-else-if="listView === 'empty'" class="o2-empty">
        <view class="o2-empty-icon" aria-hidden="true"></view>
        <text class="o2-empty-text">{{ keyword ? '未找到相关人员' : '暂无联系人' }}</text>
      </view>
      <view v-else class="list">
        <view v-for="(row, i) in rows" :key="i" class="item o2-list-item">
          <text class="avatar">{{ nameOf(row).slice(0, 1).toUpperCase() }}</text>
          <view class="body" role="button" tabindex="0" :aria-label="'查看 ' + nameOf(row) + ' 详情'" @tap="openPerson(row)" @keydown.enter="openPerson(row)" @keydown.space.prevent="openPerson(row)">
            <view class="title">{{ nameOf(row) }}</view>
            <view class="meta">{{ subOf(row) || ' ' }}</view>
          </view>
          <button class="chat-btn" size="mini" type="primary" :disabled="busyId !== ''" @tap="startChat(row)">
            聊天
          </button>
        </view>
      </view>
    </template>

    <template v-else>
      <view v-if="orgView === 'loading'" class="skeleton" aria-hidden="true">
        <view v-for="i in 4" :key="i" class="o2-skeleton skeleton-row"></view>
      </view>
      <view v-else-if="orgView === 'error'" class="tip tip-error">
        <view class="error-text">{{ orgError }}</view>
        <view class="retry-btn" role="button" tabindex="0" :aria-label="mode === 'unit' ? '重试加载单位' : '重试加载群组'" @tap="loadOrg()" @keydown.enter="loadOrg()" @keydown.space.prevent="loadOrg()">重试</view>
      </view>
      <view v-else-if="orgView === 'empty'" class="o2-empty">
        <view class="o2-empty-icon" aria-hidden="true"></view>
        <text class="o2-empty-text">{{ mode === 'unit' ? '暂无单位' : '暂无群组' }}</text>
      </view>
      <view v-else class="list">
        <view v-for="(o, i) in mode === 'unit' ? units : groups" :key="i" class="item o2-list-item">
          <text class="avatar">{{ mode === 'unit' ? '🏢' : '👥' }}</text>
          <view class="body" role="button" tabindex="0" :aria-label="mode === 'unit' ? '查看 ' + orgNameOf(o) + ' 人员' : orgNameOf(o)" @tap="mode === 'unit' ? openUnit(o) : undefined" @keydown.enter="mode === 'unit' ? openUnit(o) : undefined" @keydown.space.prevent="mode === 'unit' ? openUnit(o) : undefined">
            <view class="title">{{ orgNameOf(o) }}</view>
            <view class="meta">{{ o.id ? String(o.id) : ' ' }}</view>
          </view>
          <text v-if="mode === 'unit'" class="detail-close">›</text>
        </view>
      </view>
    </template>
    </view>

    <view class="detail-section" role="region" aria-label="详情">
    <view v-if="unitPeopleName" class="detail">
      <view class="detail-head">
        <text class="detail-title">{{ unitPeopleName }} · 人员</text>
        <text class="detail-close" role="button" tabindex="0" aria-label="关闭单位人员详情" @tap="closeUnitPeople" @keydown.enter="closeUnitPeople" @keydown.space.prevent="closeUnitPeople">关闭</text>
      </view>
      <view v-if="unitPeopleLoading" class="skeleton" aria-hidden="true">
        <view v-for="i in 4" :key="i" class="o2-skeleton skeleton-row"></view>
      </view>
      <view v-else-if="unitPeople.length === 0 && unitPeopleError" class="tip tip-error">
        <view class="error-text">{{ unitPeopleError }}</view>
        <view v-if="unitPeopleTarget" class="retry-btn" role="button" tabindex="0" aria-label="重试加载单位人员" @tap="openUnit(unitPeopleTarget)" @keydown.enter="openUnit(unitPeopleTarget)" @keydown.space.prevent="openUnit(unitPeopleTarget)">重试</view>
      </view>
      <view v-else-if="unitPeople.length === 0" class="o2-empty">
        <view class="o2-empty-icon" aria-hidden="true"></view>
        <text class="o2-empty-text">该单位暂无人员</text>
      </view>
      <view v-for="(p, i) in unitPeople" :key="i" class="item o2-list-item">
        <text class="avatar">{{ nameOf(p).slice(0, 1).toUpperCase() }}</text>
        <view class="body" role="button" tabindex="0" :aria-label="'查看 ' + nameOf(p) + ' 详情'" @tap="openPerson(p)" @keydown.enter="openPerson(p)" @keydown.space.prevent="openPerson(p)">
          <view class="title">{{ nameOf(p) }}</view>
          <view class="meta">{{ subOf(p) || ' ' }}</view>
        </view>
      </view>
    </view>

    <view v-if="detail" class="detail">
      <view class="detail-head">
        <text class="detail-title">{{ nameOf(detail) }}</text>
        <text class="detail-close" role="button" tabindex="0" aria-label="关闭人员详情" @tap="detail = null" @keydown.enter="detail = null" @keydown.space.prevent="detail = null">关闭</text>
      </view>
      <view class="detail-sub">{{ subOf(detail) || '—' }}</view>
      <view v-if="detailLoading" class="tip">加载身份与角色…</view>
      <template v-else>
        <view v-if="detailError" class="tip-error error-banner">
          <text class="error-text">{{ detailError }}</text>
          <view class="retry-btn" role="button" tabindex="0" aria-label="重试加载人员详情" @tap="openPerson(detail)" @keydown.enter="openPerson(detail)" @keydown.space.prevent="openPerson(detail)">重试</view>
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
/* R17：通讯录三分区 IA 叙事容器（查找与切换 → 名册列表 → 详情） */
.search-section,
.roster-section,
.detail-section {
  margin-bottom: 24rpx;
}
.page {
  min-height: 100vh;
  background: var(--color-bg-page);
}
.search {
  display: flex;
  gap: 16rpx;
  padding: 24rpx;
  background: var(--color-surface);
}
.input {
  flex: 1;
  border: 1px solid var(--color-border);
  border-radius: 32rpx;
  padding: 14rpx 24rpx;
  font-size: 28rpx;
  background: var(--color-bg-page);
}
.tip {
  padding: 120rpx 0;
  text-align: center;
  color: var(--color-text-secondary);
  font-size: 28rpx;
}
.tip-error {
  color: var(--color-error);
}
.error-text {
  display: block;
  margin-bottom: 12rpx;
  line-height: 1.5;
}
.retry-btn {
  display: inline-block;
  padding: 8rpx 28rpx;
  border-radius: 24rpx;
  border: 1rpx solid var(--color-error);
  color: var(--color-error);
  font-size: 26rpx;
}
.error-banner {
  padding: 24rpx 32rpx;
  text-align: center;
  background: var(--color-error-tint);
  border-bottom: 1px solid var(--color-divider);
}
.list {
  background: var(--color-surface);
}
.item {
  display: flex;
  align-items: center;
  gap: 20rpx;
  padding: 28rpx 32rpx;
  border-bottom: 1px solid var(--color-divider);
}
.avatar {
  width: 72rpx;
  height: 72rpx;
  border-radius: 50%;
  background: var(--color-primary);
  color: var(--color-surface);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 32rpx;
  font-weight: 700;
}
.body {
  flex: 1;
}
.title {
  font-size: 30rpx;
  color: var(--color-text-primary);
  font-weight: 600;
}
.meta {
  margin-top: 6rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.chat-btn {
  flex-shrink: 0;
}
/* ── 阶段 G / F1：单位·群组·人员详情 ── */
.modes {
  display: flex;
  gap: 12rpx;
  margin-bottom: 20rpx;
}
.mode {
  flex: 1;
  text-align: center;
  padding: 14rpx 0;
  font-size: 28rpx;
  color: var(--color-text-body);
  background: var(--color-surface);
  border-radius: 12rpx;
}
.mode.on {
  background: var(--color-primary);
  color: var(--color-surface);
  font-weight: 600;
}
.detail {
  background: var(--color-surface);
  border-radius: 16rpx;
  padding: 24rpx;
  margin-top: 20rpx;
}
.detail-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.detail-title {
  font-size: 30rpx;
  font-weight: 700;
  color: var(--color-text-primary);
}
.detail-close {
  font-size: 26rpx;
  color: var(--color-primary);
}
.detail-sub {
  margin-top: 8rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.detail-sec {
  margin-top: 20rpx;
}
.detail-label {
  font-size: 26rpx;
  font-weight: 600;
  color: var(--color-text-primary);
}
.detail-item {
  font-size: 26rpx;
  color: var(--color-text-body);
  padding: 8rpx 0;
}
.detail-empty {
  font-size: 26rpx;
  color: var(--color-placeholder);
  padding: 8rpx 0;
}
/* R293：首屏加载用骨架屏替代文字提示。 */
.skeleton {
  padding: 24rpx 32rpx;
  display: flex;
  flex-direction: column;
  gap: 16rpx;
}
.skeleton-row {
  height: 96rpx;
}
</style>