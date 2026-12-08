<-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 我的团队：按当前用户所属部门/群组展示同部门成员，支持搜索。
 * 数据源复用 orgApi.personByUnitDirect / personByUnitNested（与通讯录同口径），
 * 不伪造部门归属字段（O2User 无 unitId），无群组时展示空态并给出去通讯录入口。
 */
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { orgApi } from '@/services'
import type { O2User } from '@oa4rust/sdk'
import { useSession } from '@/store/session'
import { ensureAuthenticated } from '@/utils/auth-guard'

type Row = O2User & { flag?: string }

const session = useSession()
const members = ref<Row[]>([])
const keyword = ref('')
const loading = ref(false)
const error = ref('')
const loaded = ref(false)

const filtered = computed(() => {
  const q = keyword.value.trim().toLowerCase()
  if (!q) return members.value
  return members.value.filter((u) => {
    const name = String(u.name ?? u.unique ?? '')
    const uid = String(u.unique ?? '')
    const mobile = String((u as any).mobile ?? '')
    return name.toLowerCase().includes(q) || uid.toLowerCase().includes(q) || mobile.includes(q)
  })
})

function groupIds(): string[] {
  const groups = session.user?.groups
  if (!Array.isArray(groups)) return []
  return groups
    .map((g) => (typeof g === 'string' ? g : (g?.id ?? g?.name ?? '')))
    .filter(Boolean)
    .map(String)
}

async function load() {
  loading.value = true
  error.value = ''
  loaded.value = false
  try {
    const ids = groupIds()
    if (ids.length === 0) {
      members.value = []
    } else {
      let direct: any[] = []
      try {
        direct = (await orgApi.personByUnitDirect(ids)) ?? []
      } catch {
        direct = []
      }
      if (direct.length > 0) {
        members.value = direct as Row[]
      } else {
        members.value = (((await orgApi.personByUnitNested(ids)) ?? []) as Row[])
      }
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

function flagOf(row: Row): string {
  return String(row.flag ?? row.unique ?? row.id ?? '')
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
      <view class="o2-subtitle">当前账号所属部门 / 群组成员</view>
    </view>
    <view class="o2-searchbar">
      <input v-model="keyword" type="text" placeholder="搜索成员姓名 / 工号 / 手机号" aria-label="搜索团队成员" />
    </view>
    <text v-if="error" class="o2-error-banner">{{ error }}</text>
    <view v-if="loading" class="ai-skeleton-list" aria-label="加载中">
      <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
    </view>
    <view v-else-if="error" class="o2-empty-guide">
      <text>团队加载失败</text>
      <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载团队" @tap="load" @keydown.enter="load" @keydown.space.prevent="load">重试</view>
    </view>
    <view v-else-if="!members.length" class="o2-empty-guide">
      <text>当前账号未关联部门 / 群组，暂无团队成员</text>
      <text class="o2-empty-hint">来源：通讯录人员名册</text>
      <view class="o2-cta-link" role="button" tabindex="0" aria-label="前往通讯录" @tap="goContacts" @keydown.enter="goContacts" @keydown.space.prevent="goContacts">去通讯录</view>
    </view>
    <view v-else-if="!filtered.length" class="o2-empty-guide">
      <text>没有匹配的成员</text>
      <view class="o2-retry" role="button" tabindex="0" aria-label="清除搜索" @tap="keyword = ''" @keydown.enter="keyword = ''" @keydown.space.prevent="keyword = ''">清除搜索</view>
    </view>
    <view v-else class="o2-list" role="region" aria-label="团队成员列表">
      <view v-for="(u, i) in filtered" :key="flagOf(u) || i" class="o2-list-row">
        <view class="o2-row-main">
          <text class="o2-row-title">{{ u.name ?? u.unique ?? u.id ?? '—' }}</text>
        </view>
        <text class="o2-row-meta">工号 {{ u.unique ?? '—' }}　手机 {{ (u as any).mobile ?? '—' }}</text>
      </view>
    </view>
  </view>
</template>

<style scoped>
.page { min-height: 100vh; padding: var(--space-page-gutter); box-sizing: border-box; background: var(--color-bg-page); }
.o2-list { display: flex; flex-direction: column; gap: var(--space-3); }
</style>
