<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
  结算页「分享挑战码」入口（t394）。

  链路：结算页传 levelId → 点按钮调 GET /share/card/:levelID（t386）拿签名码
        → 校验形状 → 展示码 + 复制落地页链接 → 好友打开落地页解析跳关（t387）。

  合规（承接 t386/t387 note）：
    - 不接任何微信 SDK / 卡片参数 / 开放平台能力；
    - 不含任何与分享挂钩的奖励或诱导文案，不诱导分享；
    - 只生成码并复制站内落地页路径，分享行为与渠道由玩家自行决定。
-->
<template>
  <view class="share-challenge">
    <view
      v-if="!code"
      class="btn share-generate"
      data-test="share-generate"
      role="button"
      tabindex="0"
      aria-label="生成挑战分享码"
      @click="generate"
      @keydown.enter="generate"
    >{{ busy ? '生成中…' : '分享此关给好友' }}</view>
    <view v-else class="share-result">
      <text class="share-hint">把链接发给好友，TA 可直接挑战这一关：</text>
      <text class="share-code" data-test="share-code" selectable>{{ code }}</text>
      <view
        class="btn share-copy"
        data-test="share-copy"
        role="button"
        tabindex="0"
        aria-label="复制分享链接"
        @click="copy"
        @keydown.enter="copy"
      >复制分享链接</view>
    </view>
    <text v-if="tip" class="share-tip" data-test="share-tip" role="status" aria-live="polite">{{ tip }}</text>
  </view>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import * as api from '@/api/client'
import { ApiError } from '@/api/client'
import { extractShareCode, buildShareInviteUrl } from './shareInvite'

const props = defineProps<{ levelId: number }>()

const busy = ref(false)
const code = ref('')
const tip = ref('')

/** 生成分享码：端点存在但前端 0 调用是本任务要补的真实缺口。 */
async function generate() {
  if (busy.value) return
  busy.value = true
  tip.value = ''
  try {
    const card = await api.fetchShareCard(props.levelId)
    const extracted = extractShareCode(card)
    if (!extracted) {
      tip.value = '分享码生成失败，请重试'
      return
    }
    code.value = extracted
  } catch (e) {
    // 400（关卡不合法）/ 500（服务端未配签名密钥）都给同一句可读提示，
    // 不暴露堆栈、不把失败伪装成成功。
    tip.value = e instanceof ApiError ? '分享码生成失败，请重试' : '网络异常，请稍后再试'
  } finally {
    busy.value = false
  }
}

/** 复制站内落地页链接（不含任何诱导/奖励文案）。 */
function copy() {
  if (!code.value) return
  uni.setClipboardData({
    data: buildShareInviteUrl(code.value),
    success: () => uni.showToast({ title: '分享链接已复制', icon: 'success' }),
    fail: () => uni.showToast({ title: '复制失败，请手动选择复制', icon: 'none' }),
  })
}
</script>

<style scoped>
.share-challenge { margin-top: 20rpx; }
.share-generate, .share-copy { margin-top: 12rpx; }
.share-result { display: flex; flex-direction: column; gap: 8rpx; margin-top: 12rpx; }
.share-hint { font-size: 24rpx; color: var(--dim); }
.share-code { font-size: 22rpx; color: var(--text); word-break: break-all; user-select: text; }
.share-tip { font-size: 24rpx; color: var(--bad); margin-top: 8rpx; }
</style>
