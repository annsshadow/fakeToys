<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 我的团队：按当前登录人在组织库中的团队归属展示真实成员，并维护团队。
 * 权威数据源 GET /org/team/members（后端按 leader_id / team_name 过滤），无归属返回空态，
 * 不回退 session.user.groups 或全量名册冒充团队；通讯录的 personByUnitDirect/Nested 不参与本页面。
 * 写路由（t9）：POST/DELETE /org/team/members、PUT /org/team/leader；写成功后重新拉取服务器权威态。
 */
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { orgApi } from '@/services'
import type { O2User } from '@oa4rust/sdk'
import { useSession } from '@/store/session'
import { ensureAuthenticated } from '@/utils/auth-guard'

type Row = O2User & {
  id?: string
  flag?: string
  leaderId?: string
  teamName?: string
  mobile?: string
  email?: string
  unitId?: string
}

const session = useSession()
const members = ref<Row[]>([])
const keyword = ref('')
const loading = ref(false)
const error = ref('')
const loaded = ref(false)
const busy = ref(false)
const forbidden = ref(false)
const writeError = ref('')
const searchKey = ref('')
const candidates = ref<Row[]>([])
const searching = ref(false)
const searchError = ref('')
const searched = ref(false)

const leaderId = computed(() => String(members.value[0]?.leaderId ?? ''))
const teamName = computed(() => String(members.value[0]?.teamName ?? ''))
/** 本人团队下 leader_id 就是负责人会话身份，等于当前登录人 unique 时才可移人/转移。 */
const isLeader = computed(
  () => Boolean(leaderId.value) && leaderId.value === String(session.user?.unique ?? ''),
)
const canWrite = computed(() => !forbidden.value && !busy.value)
const leaderLabel = computed(() => {
  if (!leaderId.value) return '未设置'
  if (isLeader.value) return `${session.user?.name ?? '我'}（我）`
  const hit = members.value.find(
    (m) => String(m.id ?? '') === leaderId.value || String(m.unique ?? '') === leaderId.value,
  )
  return String(hit?.name ?? leaderId.value)
})
const memberFlags = computed(() => new Set(members.value.map(flagOf).filter(Boolean)))

const filtered = computed(() => {
  const q = keyword.value.trim().toLowerCase()
  if (!q) return members.value
  return members.value.filter((u) => {
    const name = String(u.name ?? u.unique ?? '')
    const uid = String(u.unique ?? '')
    const mobile = String(u.mobile ?? '')
    return name.toLowerCase().includes(q) || uid.toLowerCase().includes(q) || mobile.includes(q)
  })
})

async function load() {
  loading.value = true
  error.value = ''
  loaded.value = false
  try {
    // 后端以会话身份过滤，当前人未登录不应发起归属查询。
    if (!session.user?.unique) {
      members.value = []
    } else {
      const result = await orgApi.teamMembers()
      members.value = (((result as any)?.data ?? []) as Row[])
    }
    loaded.value = true
  } catch (e) {
    error.value = e instanceof Error ? e.message : '团队加载失败'
    loaded.value = true
  } finally {
    loading.value = false
  }
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  void load()
})

/** 团队展示名 / 写操作 flag：后端 resolve_person_id 只认 x_org_person.id 或 name。 */
function nameOf(row: Row): string {
  return String(row.name ?? row.unique ?? row.id ?? '未命名')
}
function flagOf(row: Row): string {
  return String(row.id ?? row.flag ?? row.unique ?? '')
}
function metaOf(row: Row): string {
  const parts: string[] = []
  if (row.unique) parts.push(`工号 ${row.unique}`)
  if (row.mobile) parts.push(`手机 ${row.mobile}`)
  if (row.email) parts.push(String(row.email))
  return parts.join(' · ') || '暂无联系方式'
}

interface TeamWriteFailure { message: string; forbidden: boolean }

/** 写失败归一：403 锁定维护入口；其它状态保留后端真实文案，禁止吞成通用失败。 */
function teamWriteFailure(e: any): TeamWriteFailure {
  const status = Number(e && typeof e === 'object' && typeof e.status === 'number' ? e.status : 0)
  const message = e instanceof Error && e.message ? e.message : '操作失败，请稍后重试'
  return { message, forbidden: status === 403 || message === '没有权限执行该操作' }
}

async function confirmWrite(title: string, content: string): Promise<boolean> {
  return new Promise<boolean>((resolve) => {
    uni.showModal({
      title,
      content,
      success: (m) => resolve(Boolean(m.confirm)),
      fail: () => resolve(false),
    })
  })
}

/**
 * 所有团队写的唯一出口：先占 busy（防连点叠弹窗）→ 二次确认 → 调用后端 →
 * 成功刷新列表；失败展示真实原因，403 额外锁定后续写操作。
 * 返回是否成功，供调用方决定是否清理本地候选列表。
 */
async function runTeamWrite(
  action: () => Promise<any>,
  successText: (resp: any) => string,
): Promise<boolean> {
  if (busy.value) return false
  busy.value = true
  try {
    const confirmed = await confirmWrite('确认操作', '该操作会修改团队归属，确定继续？')
    if (!confirmed) return false
    writeError.value = ''
    const resp = await action()
    uni.showToast({ title: successText(resp), icon: 'success' })
    await load()
    return true
  } catch (e) {
    const failure = teamWriteFailure(e)
    if (failure.forbidden) forbidden.value = true
    writeError.value = failure.message
    uni.showToast({ title: failure.message, icon: 'none' })
    return false
  } finally {
    busy.value = false
  }
}

async function addMember(person: Row): Promise<void> {
  const flag = flagOf(person)
  if (!flag || busy.value || forbidden.value) return
  const done = await runTeamWrite(
    () => orgApi.teamAddMembers([flag]),
    (resp) => {
      const added = Number(resp?.data?.added ?? 0)
      const skipped = Number(resp?.data?.skipped ?? 0)
      return skipped > 0 ? `已加入 ${added} 人，跳过 ${skipped} 人` : `已加入 ${added} 人`
    },
  )
  if (done) candidates.value = candidates.value.filter((p) => flagOf(p) !== flag)
}

async function removeMember(member: Row): Promise<void> {
  const flag = flagOf(member)
  if (!flag || busy.value || forbidden.value || !isLeader.value) return
  await runTeamWrite(
    () => orgApi.teamRemoveMembers([flag]),
    (resp) => (Number(resp?.data?.removed ?? 0) > 0 ? '已移出团队' : '该成员已不在团队'),
  )
}

async function transferLeader(member: Row): Promise<void> {
  const flag = flagOf(member)
  if (!flag || busy.value || forbidden.value || !isLeader.value) return
  await runTeamWrite(
    () => orgApi.teamSetLeader(flag),
    (resp) => `负责人已转移（${Number(resp?.data?.moved ?? 0)} 人）`,
  )
}

async function searchPeople(): Promise<void> {
  if (searching.value || busy.value) return
  searching.value = true
  searchError.value = ''
  try {
    const result = await orgApi.personSearch(searchKey.value.trim() || undefined)
    const rows = (((result as any)?.data ?? []) as Row[])
    candidates.value = rows.filter((p) => {
      const flag = flagOf(p)
      return Boolean(flag) && !memberFlags.value.has(flag)
    })
    searched.value = true
  } catch (e) {
    searchError.value = e instanceof Error ? e.message : '人员搜索失败'
  } finally {
    searching.value = false
  }
}

function goContacts() {
  uni.navigateTo({ url: '/pages/contacts/contacts' })
}
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">组织</view>
      <view class="o2-title">我的团队</view>
      <view class="o2-subtitle">当前账号在组织库中的真实团队成员</view>
    </view>

    <view v-if="forbidden" class="o2-error-banner" role="alert">
      没有权限执行该操作，团队维护入口已锁定；请联系团队负责人或管理员。
    </view>
    <text v-if="writeError" class="o2-error-text" role="alert">{{ writeError }}</text>
    <text v-if="error" class="o2-error-banner">{{ error }}</text>

    <view v-if="loading" class="ai-skeleton-list" aria-label="加载中">
      <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
    </view>
    <view v-else-if="error" class="o2-empty-guide">
      <text>团队加载失败</text>
      <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载团队" @tap="load" @keydown.enter="load" @keydown.space.prevent="load">重试</view>
    </view>
    <view v-else-if="!members.length" class="o2-empty-guide">
      <text>当前账号未关联团队归属，暂无团队成员</text>
      <text class="o2-empty-hint">来源：GET /org/team/members</text>
      <view class="o2-cta-link" role="button" tabindex="0" aria-label="前往通讯录" @tap="goContacts" @keydown.enter="goContacts" @keydown.space.prevent="goContacts">去通讯录</view>
    </view>
    <template v-else>
      <view class="team-summary ai-panel" role="region" aria-label="团队概览">
        <view class="team-summary-title">{{ teamName || '我的团队' }}</view>
        <text class="o2-row-meta">负责人：{{ leaderLabel }} · 成员 {{ members.length }} 人</text>
        <text v-if="!isLeader" class="team-hint">仅团队负责人可移出成员或转移负责人；你仍可把无归属人员加入本团队。</text>
      </view>
      <view class="o2-searchbar">
        <input v-model="keyword" type="text" placeholder="搜索成员姓名 / 工号 / 手机号" aria-label="搜索团队成员" />
      </view>
      <view v-if="!filtered.length" class="o2-empty-guide">
        <text>没有匹配的成员</text>
        <view class="o2-retry" role="button" tabindex="0" aria-label="清除搜索" @tap="keyword = ''" @keydown.enter="keyword = ''" @keydown.space.prevent="keyword = ''">清除搜索</view>
      </view>
      <view v-else class="o2-list" role="region" aria-label="团队成员列表">
        <view v-for="(u, i) in filtered" :key="flagOf(u) || i" class="o2-list-row">
          <view class="o2-row-main">
            <text class="o2-row-title">{{ nameOf(u) }}</text>
            <text class="o2-row-meta">{{ metaOf(u) }}</text>
          </view>
          <view class="o2-row-actions">
            <button class="o2-cta-btn is-ghost" :disabled="!canWrite || !isLeader" @tap="transferLeader(u)">设为负责人</button>
            <button class="o2-cta-btn is-danger" :disabled="!canWrite || !isLeader" @tap="removeMember(u)">移出</button>
          </view>
        </view>
      </view>
    </template>

    <view v-if="loaded && !error && session.user" class="team-add ai-panel" role="region" aria-label="添加团队成员">
      <view class="o2-field-label">添加成员</view>
      <view class="o2-searchbar">
        <input v-model="searchKey" type="text" placeholder="按姓名搜索人员" aria-label="搜索可加入的人员" @confirm="searchPeople" />
        <button class="o2-cta-btn is-ghost" :disabled="!canWrite || searching" @tap="searchPeople">{{ searching ? '搜索中…' : '搜索' }}</button>
      </view>
      <text v-if="searchError" class="o2-error-text" role="alert">{{ searchError }}</text>
      <view v-if="searched && !candidates.length" class="o2-empty-guide">
        <text>没有可加入的人员</text>
        <text class="o2-empty-hint">已在团队或搜索无结果时会出现此提示</text>
      </view>
      <view v-for="p in candidates" :key="flagOf(p)" class="o2-list-row">
        <view class="o2-row-main">
          <text class="o2-row-title">{{ nameOf(p) }}</text>
          <text class="o2-row-meta">{{ metaOf(p) }}</text>
        </view>
        <view class="o2-row-actions">
          <button class="o2-cta-btn" :disabled="!canWrite" @tap="addMember(p)">加入</button>
        </view>
      </view>
    </view>
  </view>
</template>

<style scoped>
.page { min-height: 100vh; padding: var(--space-page-gutter); box-sizing: border-box; background: var(--color-bg-page); }
.o2-list { display: flex; flex-direction: column; gap: var(--space-3); }
.team-summary { display: flex; flex-direction: column; gap: var(--space-1); margin-bottom: var(--space-3); }
.team-summary-title { font-size: var(--font-size-lg); font-weight: var(--font-weight-bold); color: var(--ink); }
.team-hint { font-size: var(--font-size-xs); color: var(--ink-muted); line-height: var(--line-height-normal); }
.team-add { display: flex; flex-direction: column; gap: var(--space-2); margin-top: var(--space-4); }
</style>
