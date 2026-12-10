<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { authApi, clientDeviceToken, messageApi, pushApi } from '@/services'
import { useSession } from '@/store/session'
import { ensureAuthenticated, LOGIN_PAGE } from '@/utils/auth-guard'
import { feedback, onceAction } from '@/ux/actionFeedback'
import { validateNewPassword } from '@/utils/password'

const session = useSession()
const groups = ref<string[]>([])
const themeDark = ref(uni.getStorageSync('oa_theme') === 'dark')

function toggleTheme() {
  themeDark.value = !themeDark.value
  const theme = themeDark.value ? 'dark' : 'light'
  uni.setStorageSync('oa_theme', theme)
  // 全局容器（App.vue onLaunch 监听）负责应用主题，各页不复制 data-theme。
  uni.$emit('oa-theme-change', theme)
  feedback.success(themeDark.value ? '已切换暗色主题' : '已切换浅色主题')
}

function refreshGroups() {
  const g = session.user?.groups
  if (Array.isArray(g)) {
    groups.value = g.map((x) => (typeof x === 'string' ? x : (x?.name ?? x?.id ?? ''))).filter(Boolean)
  }
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  refreshGroups()
  await refreshUnread()
})

async function logout() {
  await session.logout()
  uni.reLaunch({ url: LOGIN_PAGE })
}

function goCollect() {
  uni.navigateTo({ url: '/pages/collect/collect' })
}
function goMessages() {
  uni.navigateTo({ url: '/pages/message/message' })
}
function goDrafts() {
  uni.navigateTo({ url: '/pages/draft/draft' })
}

// 未读徽标：0 条必须不渲染（v-if=unreadBadge），避免空红点或 0。
const unreadCount = ref(0)

function unreadBadgeText(count: number): string {
  return count > 0 ? String(count) : ''
}

const unreadBadge = computed(() => unreadBadgeText(unreadCount.value))

async function refreshUnread() {
  const unique = session.user?.unique
  if (!unique) {
    unreadCount.value = 0
    return
  }
  try {
    const resp = await messageApi.unreadCount(unique)
    const count = resp?.data?.count
    unreadCount.value = typeof count === 'number' && count > 0 ? count : 0
  } catch {
    // 徽标只是增强：未读数读取失败不阻断我的页，也不伪造数字。
    unreadCount.value = 0
  }
}

// MOB-SCOPE-1：仅管理员显示只读系统概览，不暴露任何管理编辑页或设计器。
const overviewOpen = ref(false)
const systemOverview = computed(() => {
  const roles = Array.isArray(session.user?.roles) ? session.user.roles : []
  return roles.some((role) => typeof role === 'string' && role.toLowerCase() === 'admin')
})
const overviewSummary = computed(() => ({
  account: session.user?.unique || '—',
  groups: groups.value.length,
  roles: Array.isArray(session.user?.roles)
    ? session.user.roles.filter((role): role is string => typeof role === 'string')
    : [],
}))

// ── 推送设备注册（POST /jpush/device/create，十类功能8）──
const pushBusy = ref(false)
const pushRegistered = ref(false)

async function registerPush() {
  if (!session.user?.unique || !onceAction('mine-register-push')) return
  pushBusy.value = true
  try {
    await pushApi.deviceCreate({
      userId: session.user.unique,
      platform: 'h5',
      token: clientDeviceToken(),
    })
    pushRegistered.value = true
    feedback.success('推送注册成功')
  } catch (e: unknown) {
    feedback.error(e instanceof Error ? e.message : '注册失败')
  } finally {
    pushBusy.value = false
  }
}

// ── 修改密码（PUT /person/password，对齐桌面 Personal.vue） ──
const pwdForm = ref({ oldPassword: '', newPassword: '', confirmPassword: '' })
const pwdSaving = ref(false)

async function changePassword() {
  const pwdError = validateNewPassword(pwdForm.value.oldPassword, pwdForm.value.newPassword)
  if (pwdError) {
    uni.showToast({ title: pwdError, icon: 'none' })
    return
  }
  if (pwdForm.value.newPassword !== pwdForm.value.confirmPassword) {
    uni.showToast({ title: '两次密码不一致', icon: 'none' })
    return
  }
  pwdSaving.value = true
  try {
    const resp: any = await authApi.changePassword({
      oldPassword: pwdForm.value.oldPassword,
      newPassword: pwdForm.value.newPassword,
    })
    if (resp?.type === 'error' || resp?.success === false) {
      uni.showToast({ title: resp?.message || '修改失败', icon: 'none' })
      return
    }
    uni.showToast({ title: '密码修改成功', icon: 'success' })
    pwdForm.value = { oldPassword: '', newPassword: '', confirmPassword: '' }
  } catch (e: unknown) {
    uni.showToast({ title: e instanceof Error ? e.message : '修改失败', icon: 'none' })
  } finally {
    pwdSaving.value = false
  }
}

// ── 个人资料自助编辑（GET /personal/info / PUT /personal/update，对齐桌面 Personal.vue）──
// 后端 Option 语义：请求里省略的字段保留原值，传空串才是清空；因此只提交脏字段。
const profileOpen = ref(false)
const profileSaving = ref(false)
const profileError = ref('')
const profileOriginal = ref({ name: '', mobile: '', email: '' })
const profileForm = ref({ name: '', mobile: '', email: '' })

// 校验只提示、不阻断保存：手机非空时形如 11 位数字，邮箱非空时含 @。
const profileWarnings = computed(() => {
  const warnings: string[] = []
  const mobile = profileForm.value.mobile.trim()
  if (mobile && !/^\d{11}$/.test(mobile)) warnings.push('手机号通常为 11 位数字')
  const email = profileForm.value.email.trim()
  if (email && !email.includes('@')) warnings.push('邮箱通常包含 @')
  return warnings
})

async function toggleProfileEdit() {
  if (profileOpen.value) {
    profileOpen.value = false
    profileError.value = ''
    return
  }
  profileError.value = ''
  let info: any = null
  try {
    info = await authApi.info()
  } catch {
    // 读不到服务器原始值就退回会话身份，不阻断编辑；保存时后端仍会校验。
    info = null
  }
  const body = info?.data ?? info ?? {}
  profileOriginal.value = {
    name: typeof body.name === 'string' ? body.name : (session.user?.name ?? ''),
    mobile: typeof body.mobile === 'string' ? body.mobile : (session.user?.mobile ?? ''),
    email: typeof body.email === 'string' ? body.email : (session.user?.email ?? ''),
  }
  profileForm.value = { ...profileOriginal.value }
  profileOpen.value = true
}

// 只收集被改动的字段：把未改字段也发过去会覆盖原值（尤其空串会清空）。
function dirtyProfileFields(): Record<string, string> {
  const original = profileOriginal.value
  const patch: Record<string, string> = {}
  const name = profileForm.value.name.trim()
  if (name !== (original.name ?? '')) patch.name = name
  const mobile = profileForm.value.mobile.trim()
  if (mobile !== (original.mobile ?? '')) patch.mobile = mobile
  const email = profileForm.value.email.trim()
  if (email !== (original.email ?? '')) patch.email = email
  return patch
}

const profileDirty = computed(() => Object.keys(dirtyProfileFields()).length > 0)

async function saveProfile() {
  if (profileSaving.value) return
  profileError.value = ''
  const patch = dirtyProfileFields()
  if (Object.keys(patch).length === 0) {
    profileError.value = '没有改动需要保存'
    return
  }
  profileSaving.value = true
  try {
    const resp: any = await authApi.updateProfile(patch)
    // HTTP 200 也可能带业务错误信封，不得进入成功分支。
    if (resp?.type === 'error' || resp?.success === false) {
      profileError.value = resp?.message || '资料保存失败'
      return
    }
    // 服务器权威态：强制刷新会话身份，档案区读的是 session.user。
    await session.init(true)
    refreshGroups()
    profileOriginal.value = { ...profileForm.value }
    profileOpen.value = false
    feedback.success('资料已更新')
  } catch (e: unknown) {
    profileError.value = e instanceof Error ? e.message : '资料保存失败'
  } finally {
    profileSaving.value = false
  }
}
</script>


<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">账户</view>
      <view class="o2-title">我的</view>
      <view class="o2-subtitle">档案 / 快捷入口 / 系统设置</view>
    </view>
    <view class="profile-section" role="region" aria-label="我的档案">
      <view class="card ai-brand-fill">
        <view class="avatar">{{ (session.user?.name || 'U').slice(0, 1).toUpperCase() }}</view>
        <view class="info">
          <view class="name">{{ session.user?.name || session.user?.unique || '未登录' }}</view>
          <view class="sub">{{ session.user?.unique || '' }}</view>
        </view>
      </view>

      <view class="rows">
        <view class="row">
          <text class="k">邮箱</text>
          <text class="v">{{ session.user?.email || '—' }}</text>
        </view>
        <view class="row">
          <text class="k">手机号</text>
          <text class="v">{{ session.user?.mobile || '—' }}</text>
        </view>
        <view class="row">
          <text class="k">所属部门</text>
          <text class="v">{{ groups.length ? groups.join('、') : '—' }}</text>
        </view>
      </view>

      <view class="card entry-card ai-pressable" role="button" tabindex="0" aria-label="编辑资料" @tap="toggleProfileEdit" @keydown.enter="toggleProfileEdit" @keydown.space.prevent="toggleProfileEdit">
        <text class="entry-k">编辑资料</text>
        <text class="entry-arrow">{{ profileOpen ? '⌃' : '›' }}</text>
      </view>

      <view v-if="profileOpen" class="card profile-card" role="form" aria-label="编辑个人资料">
        <view class="pwd-title">编辑资料</view>
        <input v-model="profileForm.name" class="pwd-input" type="text" placeholder="姓名" aria-label="姓名" />
        <input v-model="profileForm.mobile" class="pwd-input" type="text" placeholder="手机号（留空表示清除）" aria-label="手机号" />
        <input v-model="profileForm.email" class="pwd-input" type="text" placeholder="邮箱（留空表示清除）" aria-label="邮箱" />
        <view class="profile-hint">留空并保存表示清除该字段；未改动的字段不会提交。</view>
        <view v-if="profileWarnings.length" class="profile-warn" role="note">{{ profileWarnings.join('；') }}</view>
        <view v-if="profileError" class="profile-error" role="alert">{{ profileError }}</view>
        <button class="pwd-btn" :disabled="profileSaving || !profileDirty" @tap="saveProfile">
          {{ profileSaving ? '保存中…' : '保存资料' }}
        </button>
      </view>
    </view>

    <view class="profile-section" role="region" aria-label="快捷设置">
      <view class="card entry-card" role="button" tabindex="0" aria-label="消息中心" @tap="goMessages" @keydown.enter.prevent="goMessages" @keydown.space.prevent="goMessages">
        <text class="entry-k">消息中心</text>
        <view class="entry-right">
          <text v-if="unreadBadge" class="entry-badge">{{ unreadBadge }}</text>
          <text class="entry-arrow">›</text>
        </view>
      </view>

      <view class="card entry-card" role="button" tabindex="0" aria-label="我的收藏" @tap="goCollect" @keydown.enter.prevent="goCollect" @keydown.space.prevent="goCollect">
        <text class="entry-k">我的收藏</text>
        <text class="entry-arrow">›</text>
      </view>

      <view class="card entry-card" role="button" tabindex="0" aria-label="我的团队" @tap="uni.navigateTo({ url: '/pages/team/team' })" @keydown.enter="uni.navigateTo({ url: '/pages/team/team' })" @keydown.space.prevent="uni.navigateTo({ url: '/pages/team/team' })">
        <text class="entry-k">我的团队</text>
        <text class="entry-arrow">›</text>
      </view>

      <view class="card entry-card" role="button" tabindex="0" aria-label="内容审核" @tap="uni.navigateTo({ url: '/pages/review/review' })" @keydown.enter="uni.navigateTo({ url: '/pages/review/review' })" @keydown.space.prevent="uni.navigateTo({ url: '/pages/review/review' })">
        <text class="entry-k">内容审核</text>
        <text class="entry-arrow">›</text>
      </view>

      <view class="card entry-card ai-pressable" role="button" tabindex="0" aria-label="草稿箱" @tap="goDrafts" @keydown.enter.prevent="goDrafts" @keydown.space.prevent="goDrafts">
        <text class="entry-k">草稿箱</text>
        <text class="entry-arrow">›</text>
      </view>

      <view class="card push-card">
        <view class="pwd-title">推送通知</view>
        <view class="push-row">
          <text class="push-desc">{{ pushRegistered ? '本机已注册推送通知' : '注册本机以接收推送通知' }}</text>
          <button class="pwd-btn push-btn" :disabled="pushBusy" @tap="registerPush">
            {{ pushBusy ? '注册中…' : pushRegistered ? '重新注册' : '开启推送' }}
          </button>
        </view>
      </view>

      <view class="card pwd-card">
        <view class="pwd-title">修改密码</view>
        <input
          v-model="pwdForm.oldPassword"
          class="pwd-input"
          password
          type="text"
          placeholder="当前密码"
          aria-label="旧密码"
        />
        <input
          v-model="pwdForm.newPassword"
          class="pwd-input"
          password
          type="text"
          placeholder="新密码（6-64 位，含字母和数字）"
          aria-label="新密码"
        />
        <input
          v-model="pwdForm.confirmPassword"
          class="pwd-input"
          password
          type="text"
          placeholder="确认新密码"
          aria-label="确认密码"
        />
        <button class="pwd-btn" :disabled="pwdSaving" @tap="changePassword">
          {{ pwdSaving ? '提交中…' : '保存新密码' }}
        </button>
      </view>

      <view class="card entry-card theme-card ai-pressable" role="button" tabindex="0" aria-label="切换深浅主题" @tap="toggleTheme" @keydown.enter="toggleTheme" @keydown.space.prevent="toggleTheme">
        <text class="entry-k">{{ themeDark ? '切换浅色主题' : '切换暗色主题' }}</text>
        <text class="theme-state">{{ themeDark ? '暗色' : '浅色' }}</text>
      </view>

      <button class="logout" @tap="logout">退出登录</button>
    </view>

    <view v-if="systemOverview" class="profile-section overview-section" role="region" aria-label="系统概览">
      <view class="card entry-card ai-pressable" role="button" tabindex="0" aria-label="系统概览（只读）" @tap="overviewOpen = !overviewOpen" @keydown.enter="overviewOpen = !overviewOpen" @keydown.space.prevent="overviewOpen = !overviewOpen">
        <text class="entry-k">系统概览（只读）</text>
        <text class="entry-arrow">{{ overviewOpen ? '⌃' : '›' }}</text>
      </view>
      <view v-if="overviewOpen" class="overview-body" role="note" aria-label="系统概览只读信息">
        <view class="row"><text class="k">账号</text><text class="v">{{ overviewSummary.account }}</text></view>
        <view class="row"><text class="k">部门数</text><text class="v">{{ overviewSummary.groups }}</text></view>
        <view class="row"><text class="k">角色</text><text class="v">{{ overviewSummary.roles.length ? overviewSummary.roles.join('、') : '—' }}</text></view>
        <view class="overview-hint">只读概览，不提供任何管理或设计器编辑入口。</view>
      </view>
    </view>
  </view>
</template>

<style scoped>
.page {
  min-height: 100vh;
  background: var(--color-bg-page);
  padding: 32rpx;
  box-sizing: border-box;
}
.profile-section {
  margin-bottom: 40rpx;
}
.card {
  display: flex;
  align-items: center;
  gap: 24rpx;
  background: var(--color-surface);
  border-radius: 20rpx;
  padding: 40rpx;
  margin-bottom: 24rpx;
}
.avatar {
  width: 96rpx;
  height: 96rpx;
  border-radius: 50%;
  background: var(--color-primary);
  color: var(--color-surface);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 44rpx;
  font-weight: 700;
}
.info {
  flex: 1;
}
.name {
  font-size: 36rpx;
  font-weight: 700;
  color: var(--color-text-primary);
}
.sub {
  margin-top: 6rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
/* 品牌渐变上的文字必须有高对比前景：白字对亮端 #5b5ee8 为 4.99:1、暗端 #4f46e5 为 6.29:1（WCAG AA 需 4.5:1）；
   暗色主题品牌填充变浅紫 #818cf8，改用深色前景 6.06:1。 */
.card.ai-brand-fill .name,
.card.ai-brand-fill .sub {
  color: var(--color-surface);
}
[data-theme='dark'] .card.ai-brand-fill .name,
[data-theme='dark'] .card.ai-brand-fill .sub {
  color: var(--dark-surface);
}
[data-theme='dark'] .avatar {
  color: var(--dark-surface);
}
.rows {
  background: var(--color-surface);
  border-radius: 20rpx;
  margin-bottom: 40rpx;
}
.row {
  display: flex;
  padding: 28rpx 32rpx;
  border-bottom: 1px solid var(--color-divider);
}
.row:last-child {
  border-bottom: none;
}
.k {
  width: 160rpx;
  color: var(--color-text-secondary);
  font-size: 28rpx;
}
.v {
  flex: 1;
  color: var(--color-text-primary);
  font-size: 28rpx;
}
.profile-card {
  display: block;
  padding: 32rpx 40rpx;
}
.profile-hint {
  margin-top: 4rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.profile-warn {
  margin-top: 4rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.profile-error {
  margin-top: 8rpx;
  font-size: 26rpx;
  color: var(--color-error);
}
.theme-card { margin-top: var(--space-2); }
.theme-state {
  color: var(--color-primary);
  font-size: var(--font-size-sm);
}
.entry-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 24rpx 28rpx;
}
.entry-k {
  font-size: 28rpx;
  color: var(--color-text-primary);
  font-weight: 600;
}
.entry-arrow {
  color: var(--color-text-secondary);
  font-size: 32rpx;
}
.entry-right {
  display: flex;
  align-items: center;
  gap: 12rpx;
}
.entry-badge {
  min-width: 36rpx;
  height: 36rpx;
  padding: 0 10rpx;
  border-radius: 999rpx;
  background: var(--color-error);
  color: var(--color-surface);
  font-size: 22rpx;
  line-height: 36rpx;
  text-align: center;
  box-sizing: border-box;
}
.overview-card {
  margin-bottom: 24rpx;
}
.overview-card .entry-card {
  margin-bottom: 0;
}
.overview-body {
  background: var(--color-surface);
  border-radius: 0 0 20rpx 20rpx;
  padding: 8rpx 32rpx 24rpx;
}
.overview-hint {
  margin-top: 12rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.push-card {
  display: block;
  padding: 32rpx 40rpx;
}
.push-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16rpx;
  margin-top: 16rpx;
}
.push-desc {
  flex: 1;
  font-size: 26rpx;
  color: var(--color-text-secondary);
}
.push-btn {
  margin: 0;
  flex-shrink: 0;
}
.logout {
  background: var(--color-surface);
  color: var(--color-error);
  border: 1px solid var(--color-error);
  border-radius: 12rpx;
  font-size: 30rpx;
}
.pwd-card {
  display: block;
  padding: 32rpx 40rpx;
}
.pwd-title {
  font-size: 30rpx;
  font-weight: 600;
  color: var(--color-text-primary);
  margin-bottom: 20rpx;
}
.pwd-input {
  background: var(--color-bg-page);
  border-radius: 10rpx;
  padding: 18rpx 24rpx;
  font-size: 28rpx;
  margin-bottom: 18rpx;
  color: var(--color-text-primary);
}
.pwd-btn {
  background: var(--color-primary);
  color: var(--color-surface);
  border-radius: 10rpx;
  font-size: 28rpx;
  margin-top: 8rpx;
}
.pwd-btn[disabled] {
  opacity: 0.6;
}
</style>
