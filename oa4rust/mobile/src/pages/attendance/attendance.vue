<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { type AttendancePreCheck, attendanceApi } from '@/services'
import { statusLabel } from '@/services/statusLabels'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { parseServerDate } from '@/utils/datetime'
import { describeLoadError } from '@/utils/loadList'
import { type MyDetailRow, toMyDetailRows } from './detailRows'

const pre = ref<AttendancePreCheck | null>(null)
const loading = ref(false)
const preError = ref('')
const checking = ref(false)

function fmtTime(value?: string): string {
  if (!value) return ''
  // iOS WebView 不认「YYYY-MM-DD HH:mm:ss」，必须经 parseServerDate 显式构造。
  const d = parseServerDate(value)
  return d ? d.toLocaleString('zh-CN') : value
}
function labelOf(checkInType?: string): string {
  if (!checkInType) return '打卡'
  const t = checkInType.toLowerCase()
  if (t.includes('out') || t === 'off' || t.includes('2')) return '下班'
  if (t.includes('in') || t === 'on' || t.includes('1')) return '上班'
  return checkInType
}

async function load() {
  loading.value = true
  preError.value = ''
  try {
    const resp = await attendanceApi.preCheck()
    pre.value = resp.data ?? null
  } catch (e) {
    // 刷新失败保留旧状态；首次失败必须给出错误，不能伪装成「未加入考勤组」。
    preError.value = describeLoadError('考勤信息加载失败', e)
  } finally {
    loading.value = false
  }
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  load()
  void loadMine()
})

async function doCheck(kind: 'checkIn' | 'checkOut'): Promise<void> {
  if (checking.value) return
  checking.value = true
  try {
    const resp = await attendanceApi.check(kind)
    const duplicated = Boolean(resp.data?.duplicated)
    uni.showToast({
      title: duplicated ? '今日已打过此卡' : kind === 'checkIn' ? '上班打卡成功' : '下班打卡成功',
      icon: duplicated ? 'none' : 'success',
    })
    await load()
  } catch (e) {
    uni.showToast({ title: e instanceof Error ? e.message : '打卡失败', icon: 'none' })
  } finally {
    checking.value = false
  }
}

// ── 外勤打卡（v2/mobile/check/ from/out，十类功能7）─────────────────────
const checkingOut = ref(false)

async function doCheckFromOut(kind: 'checkIn' | 'checkOut'): Promise<void> {
  if (checkingOut.value) return
  checkingOut.value = true
  try {
    const resp = await attendanceApi.checkFromOut(kind)
    const duplicated = Boolean(resp.data?.duplicated)
    uni.showToast({
      title: duplicated ? '今日已打过此卡' : `外勤${kind === 'checkIn' ? '上' : '下'}班打卡成功`,
      icon: duplicated ? 'none' : 'success',
    })
    await load()
  } catch (e) {
    uni.showToast({ title: e instanceof Error ? e.message : '外勤打卡失败', icon: 'none' })
  } finally {
    checkingOut.value = false
  }
}

// ── 自助假期申请（selfholidaysimple，十类功能7）────────────────────────
const leaveDate = ref('')
const leaveReason = ref('')
const leaveBusy = ref(false)

async function applyLeave(): Promise<void> {
  // 在途守卫：按钮的 :disabled 要等下一次渲染才生效，连点仍会发两次申请。
  if (leaveBusy.value) return
  if (!leaveDate.value) {
    uni.showToast({ title: '请选择假期日期', icon: 'none' })
    return
  }
  // issue-628：假期日期必须是真实存在的业务日（拒绝 2026-02-30 / 普通文字），错误保留表单与事由。
  const dm = /^(\d{4})-(\d{2})-(\d{2})$/.exec(leaveDate.value.trim())
  let validDate = Boolean(dm)
  if (validDate && dm) {
    const y = Number(dm[1])
    const mo = Number(dm[2])
    const d = Number(dm[3])
    const dt = new Date(Date.UTC(y, mo - 1, d))
    validDate = dt.getUTCFullYear() === y && dt.getUTCMonth() === mo - 1 && dt.getUTCDate() === d
  }
  if (!validDate) {
    uni.showToast({ title: '请输入有效日期（YYYY-MM-DD）', icon: 'none' })
    return
  }
  leaveBusy.value = true
  try {
    await attendanceApi.selfHolidayApply({ holidayDate: leaveDate.value, reason: leaveReason.value })
    uni.showToast({ title: '假期申请已提交', icon: 'success' })
    leaveDate.value = ''
    leaveReason.value = ''
  } catch (e) {
    uni.showToast({ title: e instanceof Error ? e.message : '申请失败', icon: 'none' })
  } finally {
    leaveBusy.value = false
  }
}

function todayRecords(): AttendancePreCheck['records'] {
  return pre.value?.records ?? []
}

// ── 我的月度考勤（v2/my/*，rev102）───────────────────────────────
const myStat = ref<Record<string, unknown> | null>(null)
const myDetails = ref<MyDetailRow[]>([])
const apiVersion = ref('')
const myLoading = ref(false)
const mineError = ref('')

let loadMineSeq = 0

async function loadMine(): Promise<void> {
  // onShow 与两个重试按钮共用本函数；用序号只让最新一次回写，避免旧响应后到覆盖新数据。
  const seq = ++loadMineSeq
  myLoading.value = true
  mineError.value = ''
  try {
    // issue-624：显式传入 UTC+8 业务年月的年/月，与打卡业务日同口径，避免月初 0-8 点回落到上一 UTC 月。
    const shifted = new Date(Date.now() + 8 * 60 * 60 * 1000)
    const statPayload = {
      year: String(shifted.getUTCFullYear()),
      month: String(shifted.getUTCMonth() + 1).padStart(2, '0'),
    }
    const [statResp, detailResp, verResp] = await Promise.allSettled([
      attendanceApi.myStatistic(statPayload),
      attendanceApi.myDetailList(),
      attendanceApi.myVersion(),
    ])
    if (seq !== loadMineSeq) return
    if (statResp.status === 'fulfilled') myStat.value = (statResp.value.data ?? null) as Record<string, unknown> | null
    if (detailResp.status === 'fulfilled') myDetails.value = toMyDetailRows(detailResp.value.data)
    if (verResp.status === 'fulfilled')
      apiVersion.value = String((verResp.value.data as { version?: string })?.version ?? '')
    const failed = [statResp, detailResp, verResp].find((r) => r.status === 'rejected')
    if (failed && failed.status === 'rejected') {
      // 部分失败也保留已拿到的统计/明细，同时把错误显示出来。
      mineError.value = describeLoadError('月度考勤加载失败', failed.reason)
    }
  } catch (e) {
    if (seq === loadMineSeq) mineError.value = describeLoadError('月度考勤加载失败', e)
  } finally {
    // 过期请求的 finally 不得复位最新请求的加载态。
    if (seq === loadMineSeq) myLoading.value = false
  }
}

function statText(): string {
  const s = myStat.value
  if (!s) return '暂无统计'
  const pick = (k: string): string => {
    const v = s[k]
    return v === undefined || v === null ? '' : String(v)
  }
  // R356: 后端 v2_my_statistic 实际返回 detailByStatus（[{status,count}]），
  // 平铺 normalCount/abnormalCount 仅为旧形状 fallback，保持旧后端兼容。
  const detail = s.detailByStatus
  const agg = { normal: 0, abnormal: 0, recognized: false }
  if (Array.isArray(detail)) {
    for (const row of detail) {
      if (!row || typeof row !== 'object') continue
      if (row.status === undefined || row.status === null) continue
      const st = String(row.status).trim().toLowerCase()
      const bucket = st === 'normal' || st === '正常' ? 'normal' : st === 'abnormal' || st === '异常' ? 'abnormal' : ''
      if (!bucket) continue
      agg.recognized = true
      const num = Number(row.count)
      if (!Number.isFinite(num)) continue
      if (bucket === 'normal') agg.normal += num
      else if (bucket === 'abnormal') agg.abnormal += num
    }
  }
  const normal = agg.recognized ? String(agg.normal) : pick('normalCount') || pick('normal') || '0'
  const abnormal = agg.recognized ? String(agg.abnormal) : pick('abnormalCount') || pick('abnormal') || '0'
  const month = pick('month') || pick('yearMonth') || '本月'
  return `${month} · 正常 ${normal} · 异常 ${abnormal}`
}
</script>


<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">考勤</view>
      <view class="o2-title">考勤打卡</view>
      <view class="o2-subtitle">打卡 / 外勤 / 假期申请 · 数据来自考勤服务</view>
    </view>
    <view class="today-section" role="region" aria-label="今日打卡">
      <view class="hero">
        <view class="date">{{ pre?.date || '今日' }}</view>
        <view class="group">{{ pre?.group?.groupName || '未加入考勤组' }}</view>
      </view>

      <view v-if="loading && !pre && !preError" class="ai-skeleton-list" aria-hidden="true">
        <view v-for="i in 3" :key="i" class="ai-skeleton-line"></view>
        <view class="ai-skeleton-line short"></view>
      </view>
      <view v-else-if="preError && !pre" class="o2-error-banner">
        <view class="o2-error-text">{{ preError }}</view>
        <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载" @tap="load()" @keydown.enter.prevent="load()" @keydown.space.prevent="load()">重试</view>
      </view>
      <block v-else>
        <view v-if="preError" class="o2-error-banner">
          <text class="o2-error-text">{{ preError }}</text>
          <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载" @tap="load()" @keydown.enter.prevent="load()" @keydown.space.prevent="load()">重试</view>
        </view>
        <view class="buttons">
          <button class="o2-cta-btn" :disabled="checking || !pre?.canCheckIn" @tap="doCheck('checkIn')">
            上班打卡
          </button>
          <button class="o2-cta-btn" :disabled="checking || !pre?.canCheckIn" @tap="doCheck('checkOut')">
            下班打卡
          </button>
        </view>
        <view class="buttons out-buttons">
          <button class="o2-cta-btn" :disabled="checkingOut || !pre?.canCheckIn" @tap="doCheckFromOut('checkIn')">
            外勤上班
          </button>
          <button class="o2-cta-btn" :disabled="checkingOut || !pre?.canCheckIn" @tap="doCheckFromOut('checkOut')">
            外勤下班
          </button>
        </view>
        <view v-if="!pre?.canCheckIn" class="o2-empty-guide">
          你尚未加入任何考勤组，暂无法打卡（请联系管理员配置考勤组）。
        </view>

        <view class="section">
          <view class="section-title">假期申请</view>
          <input v-model="leaveDate" class="leave-input" type="text" placeholder="假期日期（如 2026-10-09）" aria-label="假期日期" />
          <input v-model="leaveReason" class="leave-input" type="text" placeholder="事由（选填）" aria-label="申请事由" />
          <button class="o2-cta-btn" :disabled="leaveBusy" @tap="applyLeave">
            {{ leaveBusy ? '提交中…' : '提交假期申请' }}
          </button>
        </view>

        <view class="section">
          <view class="section-title">今日记录</view>
          <view v-if="todayRecords().length === 0" class="o2-empty-guide">今日暂无打卡记录</view>
          <view v-for="r in todayRecords()" :key="r.id" class="o2-list-row">
            <view class="rec-main">
              <text class="rec-type">{{ labelOf(r.checkInType) }}</text>
              <text class="rec-result">{{ statusLabel(r.checkInResult) || '正常' }}</text>
            </view>
            <view class="rec-meta">{{ r.sourceType ? `${r.sourceType} · ` : '' }}{{ fmtTime(r.createTime) }}</view>
          </view>
        </view>
      </block>
    </view>

    <view class="overview-section" role="region" aria-label="月度概览" v-if="!(loading && !pre && !preError) && !(preError && !pre)">
      <view class="section">
        <view class="section-title">
          我的月度考勤<text v-if="apiVersion" class="ver">v{{ apiVersion }}</text>
        </view>
        <view class="stat-line">{{ statText() }}</view>
        <view v-if="mineError && myDetails.length > 0" class="o2-error-banner" role="alert">
          <text class="o2-error-text">{{ mineError }}</text>
          <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载" @tap="loadMine()" @keydown.enter.prevent="loadMine()" @keydown.space.prevent="loadMine()">重试</view>
        </view>
      </view>
    </view>

    <view class="details-section" role="region" aria-label="考勤明细" v-if="!(loading && !pre && !preError) && !(preError && !pre)">
      <view class="section">
        <view v-if="myLoading" class="ai-skeleton-list" aria-hidden="true">
          <view v-for="i in 3" :key="i" class="ai-skeleton-line"></view>
          <view class="ai-skeleton-line short"></view>
        </view>
        <view v-else-if="myDetails.length === 0 && mineError" class="o2-error-banner">
          <view class="o2-error-text">{{ mineError }}</view>
          <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载" @tap="loadMine()" @keydown.enter.prevent="loadMine()" @keydown.space.prevent="loadMine()">重试</view>
        </view>
        <view v-else-if="myDetails.length === 0" class="o2-empty-guide">暂无考勤明细</view>
        <view v-for="d in myDetails" :key="d.id" class="o2-list-row">
          <view class="rec-main">
            <text class="rec-type">{{ d.date || '—' }}</text>
            <text class="rec-result">{{ statusLabel(d.status) || '正常' }}</text>
          </view>
        </view>
      </view>
    </view>
  </view>
</template>

<style scoped>
.today-section,
.overview-section,
.details-section {
  margin-bottom: 24rpx;
}

.page {
  min-height: 100vh;
  background: var(--color-bg-page);
  padding: 32rpx;
  box-sizing: border-box;
}
.hero {
  text-align: center;
  padding: 40rpx 0;
}
.date {
  font-size: 40rpx;
  font-weight: 700;
  color: var(--color-text-primary);
}
.group {
  margin-top: 10rpx;
  font-size: 26rpx;
  color: var(--color-text-secondary);
}
.buttons {
  display: flex;
  gap: 24rpx;
  margin: 40rpx 0;
}
.btn {
  flex: 1;
  background: var(--color-primary);
  color: var(--color-surface);
  border-radius: 14rpx;
  font-size: 30rpx;
}
.btn[disabled] {
  background: var(--color-placeholder);
}
.out-buttons {
  margin-top: -24rpx;
}
.btn-out {
  background: var(--color-warning);
}
.leave-input {
  background: var(--color-bg-page);
  border-radius: 10rpx;
  padding: 16rpx 20rpx;
  font-size: 26rpx;
  margin-bottom: 16rpx;
}
.leave-btn {
  margin-top: 8rpx;
}
.tip {
  color: var(--color-text-secondary);
  font-size: 26rpx;
  text-align: center;
  padding: 40rpx 0;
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
  border-radius: 12rpx;
  margin-bottom: 20rpx;
}
.section {
  background: var(--color-surface);
  border-radius: 16rpx;
  padding: 28rpx;
}
.section-title {
  font-size: 30rpx;
  font-weight: 700;
  color: var(--color-text-primary);
  margin-bottom: 16rpx;
}
.rec {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 20rpx 0;
  border-bottom: 1px solid var(--color-divider);
}
.rec:last-child {
  border-bottom: none;
}
.rec-main {
  display: flex;
  gap: 12rpx;
  align-items: center;
}
.rec-type {
  font-size: 28rpx;
  color: var(--color-text-primary);
  font-weight: 600;
}
.rec-result {
  font-size: 24rpx;
  color: var(--color-success-text);
}
/* 暗色：亮底的 success-text 在深色卡上仅 3.52:1，改用暗色成功令牌（实测 10.36:1）。 */
[data-theme='dark'] .rec-result {
  color: var(--dark-success);
}
.rec-meta {
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.ver {
  margin-left: 12rpx;
  font-size: 22rpx;
  color: var(--color-primary);
  font-weight: 400;
}
.stat-line {
  font-size: 26rpx;
  color: var(--color-text-body);
  margin-bottom: 16rpx;
}
</style>
