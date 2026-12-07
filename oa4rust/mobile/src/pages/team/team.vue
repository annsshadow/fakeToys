<-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 我的团队：按当前用户所属部门/群组展示同部门成员，支持搜索并发起单聊。
 * 数据源复用 orgApi.personByUnitDirect / personByUnitNested（与通讯录同口径），
 * 不伪造部门归属字段（O2User 无 unitId），无群组时展示空态并给出去通讯录入口。
 */
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { messageApi, orgApi } from '@/services'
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

async function startChat(row: Row) {
  const name = String(row.name ?? row.unique ?? '成员')
  try {
    const conversation = await messageApi.startConversation(name)
    const id = String((conversation as any)?.id ?? '')
    uni.navigateTo({
      url: '/pages/chat/chat?id=' + encodeURIComponent(id) + '&name=' + encodeURIComponent(name),
    })
  } catch (e) {
    uni.showToast({ title: e instanceof Error ? e.message : '发起会话失败', icon: 'none' })
  }
}

function goContacts() {
  uni.navigateTo({ url: '/pages/contacts/contacts' })
}
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="title">我的团队</view>
    <view class="search-box">
      <input v-model="keyword" class="search-input" type="text" placeholder="搜索成员姓名 / 工号 / 手机号" aria-label="搜索团队成员" />
    </view>
    <text v-if="error" class="tip-error">{{ error }}</text>
    <view v-if="loading" class="tip">加载中…</view>
    <view v-else-if="error" class="tip">
      <text>加载失败，请重试</text>
      <view class="retry" role="button" tabindex="0" aria-label="重试加载团队" @tap="load" @keydown.enter="load" @keydown.space.prevent="load">重试</view>
    </view>
    <view v-else-if="!members.length" class="tip">
      <text>当前账号未关联部门/群组，暂无团队成员</text>
      <view class="retry" role="button" tabindex="0" aria-label="前往通讯录" @tap="goContacts" @keydown.enter="goContacts" @keydown.space.prevent="goContacts">去通讯录</view>
    </view>
    <view v-else-if="!filtered.length" class="tip">没有匹配的成员</view>
    <view v-else class="list" role="region" aria-label="团队成员列表">
      <view v-for="(u, i) in filtered" :key="flagOf(u) || i" class="member">
        <view class="member-main">
          <text class="member-name">{{ u.name ?? u.unique }}</text>
          <text class="member-meta">{{ u.unique ?? '' }} {{ (u as any).mobile ?? '' }}</text>
        </view>
        <button class="chat-btn" :disabled="!flagOf(u)" @tap="startChat(u)">单聊</button>
      </view>
    </view>
  </view>
</template>

<style scoped>
.page { min-height: 100vh; padding: 32rpx; box-sizing: border-box; background: var(--color-bg-page); }
.title { font-size: 36rpx; font-weight: 700; color: var(--color-text-primary); margin-bottom: 24rpx; }
.search-box { margin-bottom: 24rpx; }
.search-input { min-height: 88rpx; border: 1rpx solid var(--color-border); border-radius: 16rpx; padding: 16rpx 24rpx; font-size: 28rpx; background: var(--color-surface); color: var(--color-text-primary); }
.tip { padding: 48rpx 0; text-align: center; font-size: 28rpx; color: var(--color-text-secondary); }
.tip-error { display: block; font-size: 26rpx; color: var(--color-error); margin-bottom: 12rpx; }
.retry { display: inline-flex; align-items: center; justify-content: center; min-height: 88rpx; min-width: 176rpx; margin-top: 16rpx; border-radius: 16rpx; border: 1rpx solid var(--color-primary); color: var(--color-primary); font-size: 28rpx; }
.list { display: flex; flex-direction: column; gap: 16rpx; }
.member { display: flex; align-items: center; justify-content: space-between; gap: 16rpx; min-height: 112rpx; padding: 24rpx; border-radius: 16rpx; background: var(--color-surface); }
.member-main { display: flex; flex-direction: column; gap: 8rpx; flex: 1; }
.member-name { font-size: 30rpx; color: var(--color-text-primary); }
.member-meta { font-size: 24rpx; color: var(--color-text-secondary); }
.chat-btn { min-height: 88rpx; min-width: 132rpx; line-height: 88rpx; font-size: 26rpx; color: var(--color-primary); background: var(--color-primary-soft); border-radius: 16rpx; margin: 0; }
</style>
