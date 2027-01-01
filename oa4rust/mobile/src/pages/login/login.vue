<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { authApi } from '@/services'
import { useSession } from '@/store/session'
import { navigateHome } from '@/utils/auth-guard'

const session = useSession()
const credential = ref('')
const password = ref('')
const submitting = ref(false)
const error = ref('')
const captchaOpen = ref(false)
const captchaImage = ref('')
const captchaId = ref('')
const captchaAnswer = ref('')
const captchaBusy = ref(false)

async function onShowGuard() {
  // 已登录则直接进工作台，避免重复显示登录页。
  // 不用 ensureAuthenticated：未登录时它会 reLaunch 到登录页自身，
  // 在微信小程序上 reLaunch 当前页会重触发 onShow → 无限重载循环。
  await session.init()
  if (session.isAuthenticated) navigateHome()
}

async function refreshCaptcha() {
  captchaBusy.value = true
  error.value = ''
  try {
    const result = await authApi.captcha()
    captchaId.value = result.id ?? ''
    captchaImage.value = result.image ?? ''
    captchaAnswer.value = ''
  } catch (e) {
    error.value = e instanceof Error ? e.message : '验证码加载失败'
  } finally {
    captchaBusy.value = false
  }
}

function toggleCaptcha() {
  captchaOpen.value = !captchaOpen.value
  if (captchaOpen.value && !captchaImage.value) void refreshCaptcha()
}

async function submit() {
  if (!credential.value || !password.value) {
    error.value = '请输入账号和密码'
    return
  }
  submitting.value = true
  error.value = ''
  try {
    if (captchaOpen.value) {
      await session.login(credential.value, password.value, captchaId.value, captchaAnswer.value)
    } else {
      await session.login(credential.value, password.value)
    }
    navigateHome()
  } catch (e) {
    error.value = e instanceof Error ? e.message : '登录失败'
  } finally {
    submitting.value = false
  }
}

onShow(onShowGuard)
</script>


<template>
  <view class="login ai-surface-gradient">
    <view class="brand-zone">
      <view class="brand-mark" aria-hidden="true">
        <svg class="brand-mark-svg" viewBox="0 0 48 48" fill="none" xmlns="http://www.w3.org/2000/svg">
          <rect x="2" y="2" width="44" height="44" rx="12" fill="currentColor" />
          <rect x="13" y="13" width="9" height="9" rx="2.5" fill="#ffffff" />
          <rect x="26" y="13" width="9" height="9" rx="2.5" fill="#ffffff" opacity="0.72" />
          <rect x="13" y="26" width="9" height="9" rx="2.5" fill="#ffffff" opacity="0.72" />
          <rect x="26" y="26" width="9" height="9" rx="2.5" fill="#ffffff" opacity="0.48" />
        </svg>
      </view>
      <view class="brand">OA4Rust Mobile</view>
      <text class="brand-tagline">一站式移动协同办公，让工作更从容</text>
    </view>
    <view class="form pct-login-card">
      <view class="o2-form-field">
        <text class="o2-field-label">账号</text>
        <input v-model="credential" type="text" placeholder="工号 / 用户名" aria-label="账号" />
      </view>
      <view class="o2-form-field">
        <text class="o2-field-label">密码</text>
        <input v-model="password" type="password" placeholder="密码" aria-label="密码" />
      </view>
      <text class="captcha-toggle" role="button" tabindex="0" aria-label="验证码选项" @tap="toggleCaptcha" @keydown.enter="toggleCaptcha" @keydown.space.prevent="toggleCaptcha">验证码选项（选填）</text>
      <view v-if="captchaOpen" class="captcha-section">
        <image v-if="captchaImage" class="captcha-image" :src="captchaImage" mode="aspectFit" aria-label="验证码图片" />
        <button class="captcha-refresh" :disabled="captchaBusy" @tap="refreshCaptcha">{{ captchaBusy ? '加载中…' : '刷新验证码' }}</button>
        <input v-model="captchaAnswer" class="captcha-input" type="text" placeholder="验证码（选填）" aria-label="验证码答案" />
      </view>
      <text v-if="error" class="error" role="alert" aria-live="assertive">{{ error }}</text>
      <button class="submit ai-brand-fill" :disabled="submitting" @tap="submit">
        {{ submitting ? '登录中…' : '登 录' }}
      </button>
    </view>
  </view>
</template>

<style scoped>
.login {
  min-height: 100vh;
  padding: 88rpx 40rpx 64rpx;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
}
.brand-zone {
  margin-bottom: 56rpx;
}
.brand-mark {
  width: 96rpx;
  height: 96rpx;
  color: var(--color-primary);
  margin-bottom: 32rpx;
}
.brand-mark-svg {
  width: 96rpx;
  height: 96rpx;
  display: block;
}
.brand {
  font-size: 48rpx;
  font-weight: 700;
  line-height: 1.25;
  color: var(--color-primary);
}
.brand-tagline {
  display: block;
  margin-top: 16rpx;
  font-size: 26rpx;
  line-height: 1.5;
  color: var(--color-text-secondary);
}
.form {
  display: flex;
  flex-direction: column;
  gap: 32rpx;
  padding: 40rpx 32rpx;
  background: var(--color-surface);
  border: 1rpx solid var(--color-border);
  border-radius: 24rpx;
  box-shadow: var(--elev-2);
}
.field {
  display: flex;
  flex-direction: column;
  gap: 12rpx;
}
.label {
  font-size: 26rpx;
  color: var(--color-text-secondary);
}
.field input {
  border: 1px solid var(--color-border);
  border-radius: 12rpx;
  padding: 20rpx 24rpx;
  font-size: 30rpx;
  background: var(--color-surface);
}
.captcha-toggle {
  font-size: 24rpx;
  color: var(--color-primary);
  text-decoration: underline;
  min-height: 44rpx;
  line-height: 44rpx;
}
.captcha-section {
  display: flex;
  flex-direction: column;
  gap: 12rpx;
}
.captcha-image {
  width: 240rpx;
  height: 80rpx;
  align-self: flex-start;
}
.captcha-refresh {
  align-self: flex-start;
  min-height: 44rpx;
  font-size: 24rpx;
  color: var(--color-primary);
  background: var(--color-surface);
}
.captcha-input {
  border: 1px solid var(--color-border);
  border-radius: 12rpx;
  padding: 20rpx 24rpx;
  font-size: 30rpx;
  background: var(--color-surface);
}
.error {
  color: var(--color-error);
  font-size: 26rpx;
}
.submit {
  margin-top: 8rpx;
  min-height: 88rpx;
  line-height: 88rpx;
  background: var(--color-primary);
  color: var(--color-surface);
  border-radius: 16rpx;
  font-size: 32rpx;
  font-weight: 600;
}
.submit[disabled] {
  opacity: 0.6;
}
/* #ifdef H5 */
/* t2 §4.2 统一 H5 登录骨架：仅 H5 编译产物生效，小程序端维持 rpx 原值 */
.login {
  max-width: 480px;
  width: 100%;
  margin: 0 auto;
  padding: 24px 16px 32px;
}
.brand-zone { margin-bottom: 24px; }
.brand-mark, .brand-mark-svg { width: 48px; height: 48px; margin-bottom: 8px; }
.brand { font-size: 20px; }
.brand-tagline { margin-top: 8px; font-size: 12px; }
.form {
  gap: 16px;
  padding: 24px 16px;
  border-radius: var(--pct-radius-lg, 16px);
  background: var(--pct-surface-solid, var(--color-surface));
  border: 1px solid var(--pct-border-hairline, var(--color-border));
}
.field, .o2-field { gap: 6px; }
.label, .o2-field-label { font-size: 12px; }
.field input, .captcha-input {
  min-height: 44px;
  box-sizing: border-box;
  padding: 0 12px;
  border-radius: var(--pct-radius-sm, 8px);
  font-size: 14px;
}
.error {
  display: block;
  box-sizing: border-box;
  padding: 20px;
  border-radius: var(--pct-radius-lg, 16px);
  background: var(--color-error-glow);
  border: 1px solid var(--color-error);
  text-align: center;
  font-size: 12px;
}
.submit {
  margin-top: 0;
  min-height: 44px;
  line-height: 44px;
  border-radius: var(--pct-radius-sm, 8px);
  font-size: 16px;
}
.captcha-toggle, .captcha-refresh { min-height: 44px; line-height: 44px; }
/* #endif */
</style>
