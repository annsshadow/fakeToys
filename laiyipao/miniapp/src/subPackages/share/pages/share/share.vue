<template>
  <view class="page-root">
    <view class="pad safe-bottom">
      <view class="section-kicker r5-section r5-enter">
        <text class="section-kicker-cn">分享落地</text>
        <text class="section-kicker-en">SHARE LINK · CHALLENGE</text>
      </view>
      <view v-if="resolving" class="card" role="status" aria-busy="true" aria-label="数据加载中">
        <text class="muted">加载中…</text>
        <view v-for="n in 2" :key="n" class="skeleton-row">
          <view class="skeleton-bar" style="width: 62%" />
        </view>
      </view>
      <view v-else class="r3-empty" aria-live="polite" role="status">
        <view class="r3-empty-slot">{{ failed ? '!' : '✓' }}</view>
        <text class="r3-empty-title">{{ failed ? '分享暂时打不开' : '分享定位成功' }}</text>
        <text class="r3-empty-reason">{{ tip }}</text>
        <text
          v-if="canRetry"
          class="r3-empty-action share-retry"
          role="button"
          tabindex="0"
          aria-label="重新解析分享码"
          @click="retryResolve"
          @keydown.enter="retryResolve"
          @keydown.space.prevent="retryResolve"
        >重新解析 →</text>
        <text
          v-else
          class="r3-empty-action"
          role="button"
          tabindex="0"
          aria-label="返回关卡"
          @click="goStage"
          @keydown.enter="goStage"
          @keydown.space.prevent="goStage"
        >返回关卡 →</text>
      </view>
    </view>
  </view>
</template>

<script setup lang="ts">
/**
 * 分享码落地页（接 t386 的 POST /share/resolve）。
 *
 * 为什么不放在 App.vue onLaunch：正常冷启动不带分享码，若在那里做解析
 * 就会对每次启动都弹「无分享码」，明显错误。分享链接指向本页并带
 * `?share_code=...`，只有真正从分享码进入才会走到解析分支。
 *
 * 合规：本页只做「解析已生成的分享码 → 跳到目标关卡」，
 * 不接微信 SDK / 不读卡片参数 / 无诱导文案 / 无分享奖励。
 */
import { ref } from 'vue'
import { onLoad } from '@dcloudio/uni-app'
import * as api from '@/api/client'
import { useGameStore } from '@/store/game'
import { parseShareLanding } from './shareLanding'

const store = useGameStore()
const tip = ref('分享解析中…')
const resolving = ref(true)
const failed = ref(false)
// t226 L5：只有可恢复的失败（网络/服务端）才给重试；无效码/过期码是确定性失败。
const canRetry = ref(false)
// onLoad 在同一页面实例上可能重复触发（返回再进 / 重定向回退）：
// 分享码只消费一次，避免重复解析与重复 redirectTo。
let handled = false
// 重试按钮复用同一个分享码；onLoad 消费后不再变化。
let pendingCode = ''

function toast(title: string): void {
  uni.showToast({ title, icon: 'none' })
}

function finishResolve(): void {
  resolving.value = false
}

function goStage(): void {
  uni.redirectTo({ url: '/pages/stage/stage' })
}

/** 解析分享码：onLoad 首次进入与用户点「重新解析」共用同一条路径。 */
async function resolveCode(code: string): Promise<void> {
  canRetry.value = false
  failed.value = false
  resolving.value = true
  tip.value = '分享解析中…'

  // POST /share/resolve 挂 requireUser：解析者身份必须来自令牌。
  // 落地页可能是一次全新打开，先确保登录态（已有令牌则复用，不新建游客号）。
  if (!store.loggedIn) {
    const ok = await store.login()
    if (!ok) {
      tip.value = '请先登录后再打开分享'
      failed.value = true
      toast(tip.value)
      canRetry.value = true
      finishResolve()
      return
    }
  }

  try {
    const card = await api.resolveShareCard(code)
    // t515：只信服务端返回的 level_id，绝不从前端 payload 猜关卡 —— 防止跳错关。
    // 但「信」不等于「无条件跳」：接口 200 却返回畸形 level_id（缺失/0/负数/
    // 小数/字符串）时若直接 redirectTo 会跳到坏关卡（?level=undefined）。这是
    // 数据完整性缺口，不是 400/网络，必须单独挡下给可读提示，不猜默认关卡。
    const raw = card?.level_id
    const levelId = typeof raw === 'number' ? raw : NaN
    if (!Number.isInteger(levelId) || levelId <= 0) {
      tip.value = '分享码对应的关卡无效'
      failed.value = true
      toast(tip.value)
      finishResolve()
      return
    }
    tip.value = `已定位关卡：${card.title || levelId}`
    uni.redirectTo({ url: `/pages/stage/stage?level=${levelId}` })
  } catch (e) {
    const err = e as { status?: number; code?: string }
    // t517：过期码是 410 + code=share_expired，与「无效码」对用户是不同处置：
    // 过期可让分享者重新生成，无效码则是链接本身坏了。优先按 code 判定，
    // 兼容只拿到 status 的旧客户端路径（status 410 同样归到过期）。
    if (err.code === 'share_expired' || err.status === 410) {
      tip.value = '分享链接已过期'
    } else if (err.status === 400) {
      // 无效 / 篡改码：service 统一 ErrBadInput，不泄漏内部信息。
      tip.value = '无效分享码'
    } else {
      // 网络失败 / 服务端其它错误：可读提示，不静默、不跳错关。
      tip.value = '网络异常，请稍后重试'
      canRetry.value = true
    }
    failed.value = true
    toast(tip.value)
    finishResolve()
  }
}

function retryResolve(): void {
  if (!pendingCode || !canRetry.value) return
  void resolveCode(pendingCode)
}

onLoad(async (query?: Record<string, string>) => {
  if (handled) return
  handled = true
  const parsed = parseShareLanding(query)
  if (!parsed.ok) {
    tip.value = parsed.message
    failed.value = true
    toast(parsed.message)
    finishResolve()
    return
  }
  pendingCode = parsed.code
  await resolveCode(pendingCode)
})
</script>

<style scoped>
</style>
