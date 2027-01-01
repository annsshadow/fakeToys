<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="login-container">
    <!-- 克制的单色系电靛网格背景：粒子骨架保留（性能/生命周期契约），配色与强度已收敛 -->
    <canvas ref="canvasRef" class="particle-canvas"></canvas>

    <div class="login-wrapper">
      <div class="login-card glass-card pct-login-card">
        <!-- Logo -->
        <div class="login-header pct-login-brand">
          <div class="logo-mark">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M12 2 2 12l10 10 10-10L12 2Z" />
              <path d="M12 7 7 12l5 5 5-5-5-5Z" />
            </svg>
          </div>
          <h1 class="logo-title pct-login-title">oa4rust</h1>
          <p class="logo-subtitle">统一、高效的现代化办公平台</p>
        </div>

        <!-- 登录表单 -->
        <form @submit.prevent="handleLogin" class="login-form">
          <div class="form-group pct-field">
            <label for="login-username" class="form-label">用户名</label>
            <input
              id="login-username"
              v-model="username"
              type="text"
              class="form-input"
              autocomplete="username"
              placeholder="请输入用户名"
              autofocus
              :disabled="loading"
            />
          </div>

          <div class="form-group pct-field">
            <label for="login-password" class="form-label">密码</label>
            <div class="password-wrapper">
              <input
                id="login-password"
                v-model="password"
                :type="showPassword ? 'text' : 'password'"
                class="form-input"
                autocomplete="current-password"
                placeholder="请输入密码"
                :disabled="loading"
              />
              <button
                type="button"
                class="eye-btn"
                aria-label="显示或隐藏密码"
                :aria-pressed="showPassword"
                @click="showPassword = !showPassword"
              >
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path :d="eyeIconPath" />
                </svg>
              </button>
            </div>
          </div>

          <!-- 验证码（需要时显示） -->
          <div v-if="showCaptcha" class="form-group pct-field">
            <label for="login-captcha" class="form-label">验证码</label>
            <div class="captcha-row">
              <input
                id="login-captcha"
                v-model="captchaAnswer"
                type="text"
                class="form-input captcha-input"
                placeholder="请输入验证码"
                :disabled="loading"
              />
              <button
                type="button"
                class="captcha-refresh"
                aria-label="刷新验证码"
                @click="refreshCaptcha"
              >
                <img :src="captchaUrl" alt="验证码" class="captcha-img" />
              </button>
            </div>
          </div>

          <div v-if="error" class="error-msg" role="alert" aria-live="assertive">{{ error }}</div>

          <button
            type="submit"
            class="login-btn"
            :disabled="loading || !username || !password"
          >
            <span v-if="loading" class="spinner"></span>
            <span v-else>登 录</span>
          </button>
        </form>

        <!-- 第三方登录 -->
        <div class="oauth-section">
          <div class="divider"><span>其他登录方式</span></div>
          <div class="oauth-buttons">
            <button
              v-for="provider in oauthProviders"
              :key="provider.id"
              class="oauth-btn"
              @click="handleOauth(provider)"
              :title="provider.name"
              :aria-label="provider.name"
            >
              <span class="oauth-icon">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path :d="provider.icon" />
                </svg>
              </span>
            </button>
          </div>
        </div>

        <!-- 系统状态 -->
        <div v-if="systemUninitialized" class="init-warning">
          <svg class="init-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M12 9v4 M12 17h.01" />
            <path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0Z" />
          </svg>
          <span>系统尚未初始化，请先设置管理员密码</span>
        </div>
      </div>

      <!-- 右侧极简品牌阐述 -->
      <div class="login-decoration">
        <div class="deco-content">
          <div class="deco-logo" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
              <path d="M12 2 2 12l10 10 10-10L12 2Z" />
              <path d="M12 7 7 12l5 5 5-5-5-5Z" />
            </svg>
          </div>
          <h2>oa4rust</h2>
          <p class="deco-tagline">让组织协作更简单、更流畅</p>
          <div class="capability-tags">
            <span class="capability-tag">统一身份</span>
            <span class="capability-tag">流程协同</span>
            <span class="capability-tag">数据洞察</span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { api, resolveLandingPath, resolveSafeRedirect } from '@oa4rust/sdk'
import { useSession } from '@oa4rust/sdk/vue'
import { useRoute, useRouter } from 'vue-router'

const router = useRouter()
const route = useRoute()
const session = useSession()

const username = ref('')
const password = ref('')
const captchaAnswer = ref('')
const showPassword = ref(false)
const loading = ref(false)
const error = ref('')
const systemUninitialized = ref(false)
const showCaptcha = ref(false)
const captchaUrl = ref('')

const canvasRef = ref<HTMLCanvasElement>()
let animFrame: number | null = null

// 密码显隐线性图标（lucide 风格内联 SVG path，无第三方依赖）
const EYE_PATH = 'M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z'
const EYE_OFF_PATH = 'M10.7 5a10.7 10.7 0 0 1 11.2 6.6 1 1 0 0 1 0 .7 10.7 10.7 0 0 1-1.4 2.5 M14.1 14.1a3 3 0 0 1-4.2-4.2 M17.5 17.5a10.7 10.7 0 0 1-15.4-5.1 1 1 0 0 1 0-.7A10.7 10.7 0 0 1 6.6 6.6 M2 2l20 20'
const eyeIconPath = computed(() => (showPassword.value ? EYE_OFF_PATH : EYE_PATH))

// OAuth 提供商：id/name/redirect 保持原值，icon 改为线性 SVG path
const oauthProviders = [
  { id: 'qywx', name: '企业微信', icon: 'M3 21h18 M5 21V7l7-4 7 4v14 M9 21v-9h6v9', redirect: '/oauth/callback/qywx' },
  { id: 'dingding', name: '钉钉', icon: 'm19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16Z', redirect: '/oauth/callback/dingding' },
  { id: 'mpweixin', name: '微信', icon: 'M21 11.5a8.4 8.4 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.4 8.4 0 0 1-3.8-.9L3 21l1.9-5.7a8.4 8.4 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.4 8.4 0 0 1 3.8-.9h.5a8.5 8.5 0 0 1 8 8v.5Z', redirect: '/oauth/callback/mpweixin' },
  { id: 'sso', name: '统一认证', icon: 'M20 13c0 5-3.5 7.5-7.7 9a1 1 0 0 1-.6 0C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.2-2.7a1.2 1.2 0 0 1 1.6 0C14.5 3.8 17 5 19 5a1 1 0 0 1 1 1v7Z M9 12l2 2 4-4', redirect: '/sso' },
]

const captchaId = ref('')

async function refreshCaptcha(): Promise<void> {
  try {
    // 走 SDK 单例解析入口注入的 /oa4rust-api 部署前缀，避免裸路径 404。
    const resp = await fetch(api.resolveDownloadUrl('/authentication/captcha'), { credentials: 'include' })
    const data = (await resp.json()) as { data: { image: string; id: string } }
    captchaUrl.value = `data:image/png;base64,${data.data.image}`
    captchaId.value = data.data.id
  } catch {
    showCaptcha.value = false
  }
}

async function handleLogin(): Promise<void> {
  if (loading.value || !username.value || !password.value) return

  loading.value = true
  error.value = ''

  try {
    await session.login(username.value, password.value, captchaId.value, captchaAnswer.value)
    const target = resolveSafeRedirect(route.query.redirect)
    // 目标必须是已注册路由且不是登录页本身；未知目标（如已裁撤的 /dashboard）回默认落地页，
    // 无权限目标（/admin 非管理员）由路由守卫兜底到工作台。
    router.replace(
      resolveLandingPath(target, (path) => {
        const resolved = router.resolve(path)
        return typeof resolved.name === 'string' && resolved.name !== 'Login'
      }),
    )
  } catch (e: unknown) {
    const msg = e instanceof Error ? e.message : '登录失败，请重试'
    error.value = msg
    if (msg.includes('captcha') || msg.includes('验证码')) {
      showCaptcha.value = true
      refreshCaptcha()
    }
  } finally {
    loading.value = false
  }
}

function handleOauth(provider: { id: string; name: string; icon: string; redirect: string }): void {
  window.location.href = api.resolveDownloadUrl(
    `/authentication/oauth/login/${encodeURIComponent(provider.id)}/code/redirect`,
  )
}

// 电靛单色系网格背景动画（骨架与性能/生命周期契约一致，配色已去霓虹青）
function initParticles(): void {
  const canvas = canvasRef.value
  if (!canvas) return

  const ctx = canvas.getContext('2d')
  if (!ctx) return

  const dpr = Math.min(2, window.devicePixelRatio || 1)
  canvas.width = Math.floor(window.innerWidth * dpr)
  canvas.height = Math.floor(window.innerHeight * dpr)
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  const viewWidth = window.innerWidth
  const viewHeight = window.innerHeight

  interface Particle {
    x: number
    y: number
    vx: number
    vy: number
    size: number
    opacity: number
  }

  const particles: Particle[] = []
  const count = Math.min(80, Math.floor((viewWidth * viewHeight) / 15000))

  for (let i = 0; i < count; i++) {
    particles.push({
      x: Math.random() * viewWidth,
      y: Math.random() * viewHeight,
      vx: (Math.random() - 0.5) * 0.5,
      vy: (Math.random() - 0.5) * 0.5,
      size: Math.random() * 2 + 1,
      opacity: Math.random() * 0.5 + 0.2,
    })
  }

  function animate(): void {
    ctx.clearRect(0, 0, viewWidth, viewHeight)

    for (const p of particles) {
      p.x += p.vx
      p.y += p.vy
      if (p.x < 0 || p.x > viewWidth) p.vx *= -1
      if (p.y < 0 || p.y > viewHeight) p.vy *= -1

      ctx.beginPath()
      ctx.arc(p.x, p.y, p.size, 0, Math.PI * 2)
      ctx.fillStyle = `rgba(79, 70, 229, ${p.opacity * 0.35})`
      ctx.fill()
    }

    // 每帧最多 LINE_LIMIT 条连线，杜绝无界 O(n²)；电靛极淡呈现克制网格
    const LINE_LIMIT = 60
    let links = 0
    outer: for (let i = 0; i < particles.length; i++) {
      for (let j = i + 1; j < particles.length; j++) {
        const dx = particles[i].x - particles[j].x
        const dy = particles[i].y - particles[j].y
        const dist = Math.sqrt(dx * dx + dy * dy)
        if (dist < 150) {
          ctx.beginPath()
          ctx.moveTo(particles[i].x, particles[i].y)
          ctx.lineTo(particles[j].x, particles[j].y)
          ctx.strokeStyle = `rgba(79, 70, 229, ${0.05 * (1 - dist / 150)})`
          ctx.lineWidth = 0.5
          ctx.stroke()
          links++
          if (links >= LINE_LIMIT) break outer
        }
      }
    }

    animFrame = requestAnimationFrame(animate)
  }

  animate()
}

function cleanupParticles(): void {
  // t850：cancel 后必须置空，handleVisibility 的恢复分支靠它判断是否重新启动。
  if (animFrame !== null) cancelAnimationFrame(animFrame)
  animFrame = null
}

function handleResize(): void {
  const canvas = canvasRef.value
  if (!canvas) return
  const dpr = Math.min(2, window.devicePixelRatio || 1)
  canvas.width = Math.floor(window.innerWidth * dpr)
  canvas.height = Math.floor(window.innerHeight * dpr)
  canvas.getContext('2d')?.setTransform(dpr, 0, 0, dpr, 0, 0)
}

/** 页面切到后台时暂停 rAF；回到前台再续，减少无意义的后台 CPU/GPU 占用。 */
function handleVisibility(): void {
  if (document.hidden) {
    cleanupParticles()
  } else if (!animFrame) {
    initParticles()
  }
}

onMounted(() => {
  initParticles()
  window.addEventListener('resize', handleResize)
  document.addEventListener('visibilitychange', handleVisibility)
})

onBeforeUnmount(() => {
  cleanupParticles()
  window.removeEventListener('resize', handleResize)
  document.removeEventListener('visibilitychange', handleVisibility)
})
</script>

<style scoped>
.login-container {
  position: relative;
  height: 100vh;
  width: 100vw;
  box-sizing: border-box;
  padding: 24px;
  overflow: hidden;
  background: var(--pct-bg-base, var(--bg-base));
  display: flex;
  align-items: center;
  justify-content: center;
}

.particle-canvas {
  position: fixed;
  inset: 0;
  z-index: 0;
  opacity: 0.7;
}

.login-wrapper {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--pct-space-6);
  max-width: min(420px, 100%);
  width: 100%;
}

.login-card {
  width: min(420px, 100%);
  padding: 32px;
  flex-shrink: 0;
  border-radius: var(--pct-radius-lg, 16px);
  background: var(--pct-surface-solid, var(--bg-surface));
  background-image: none;
  backdrop-filter: none;
  border: 1px solid var(--pct-border-hairline, var(--border-subtle));
  box-shadow: var(--pct-shadow-1);
}

.login-header {
  text-align: center;
  margin-bottom: var(--pct-space-6);
}

.logo-mark {
  width: 40px;
  height: 40px;
  margin: 0 auto 12px;
  color: var(--color-primary);
}

.logo-mark svg {
  width: 100%;
  height: 100%;
}

.logo-title {
  font-family: Inter, 'PingFang SC', 'Microsoft YaHei', sans-serif;
  font-size: var(--pct-fs-lg, 20px);
  font-weight: 700;
  color: var(--text-primary);
  letter-spacing: 2px;
  margin-bottom: 8px;
}

.logo-subtitle {
  font-size: var(--pct-fs-xs, 12px);
  color: var(--text-muted);
  letter-spacing: 0;
}

.login-form {
  display: flex;
  flex-direction: column;
  gap: var(--pct-space-4);
}

.form-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.form-label {
  font-size: var(--pct-fs-xs, 12px);
  color: var(--text-secondary);
  font-weight: 500;
  letter-spacing: 0;
}

.form-input {
  background: var(--bg-elevated);
  border: 1px solid var(--border-subtle);
  border-radius: var(--pct-radius-md, 12px);
  min-height: var(--pct-control-lg, 40px);
  box-sizing: border-box;
  padding: 0 12px;
  color: var(--text-primary);
  font-size: 14px;
  outline: none;
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.form-input:focus {
  border-color: var(--color-primary);
  box-shadow: var(--border-glow);
}

.form-input:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.password-wrapper {
  position: relative;
  display: flex;
  align-items: center;
}

.password-wrapper .form-input {
  width: 100%;
  padding-right: 44px;
}

.eye-btn {
  position: absolute;
  right: 12px;
  padding: 4px;
  background: none;
  border: none;
  color: var(--text-muted);
  cursor: pointer;
  opacity: 0.8;
  transition: color var(--transition-fast), opacity var(--transition-fast);
}

.eye-btn svg {
  display: block;
  width: 18px;
  height: 18px;
}

.eye-btn:hover {
  color: var(--color-primary);
  opacity: 1;
}

.captcha-row {
  display: flex;
  gap: 12px;
  align-items: center;
}

.captcha-input {
  flex: 1;
}

.captcha-refresh {
  display: block;
  padding: 0;
  background: none;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-sm);
  cursor: pointer;
  line-height: 0;
}

.captcha-refresh:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.captcha-img {
  display: block;
  width: 100px;
  height: 40px;
  border-radius: var(--radius-sm);
  object-fit: cover;
}

.error-msg {
  background: var(--color-error-glow);
  border: 1px solid var(--color-error);
  color: var(--color-error);
  padding: 10px 14px;
  border-radius: var(--radius-md);
  font-size: 13px;
}

.login-btn {
  background: var(--color-primary);
  border: none;
  border-radius: var(--pct-radius-sm, 8px);
  min-height: var(--pct-control-lg, 40px);
  padding: 0 16px;
  color: var(--text-inverse);
  font-size: var(--pct-fs-sm, 13px);
  font-weight: 600;
  letter-spacing: 2px;
  cursor: pointer;
  transition: opacity var(--transition-fast), transform var(--transition-fast);
}

.login-btn:hover:not(:disabled) {
  opacity: 0.9;
  transform: translateY(-1px);
}

.login-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.spinner {
  display: inline-block;
  width: 16px;
  height: 16px;
  border: 2px solid rgba(255,255,255,0.3);
  border-top-color: white;
  border-radius: 50%;
  animation: spin 0.6s linear infinite;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

.oauth-section {
  margin-top: var(--pct-space-6);
}

.divider {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 16px;
  color: var(--text-muted);
  font-size: 12px;
}

.divider::before,
.divider::after {
  content: '';
  flex: 1;
  height: 1px;
  background: var(--border-subtle);
}

.oauth-buttons {
  display: flex;
  justify-content: center;
  gap: var(--pct-space-2);
}

.oauth-btn {
  width: var(--pct-control-lg, 40px);
  height: var(--pct-control-lg, 40px);
  border-radius: var(--pct-radius-sm, 8px);
  border: 1px solid var(--border-subtle);
  background: var(--bg-elevated);
  color: var(--text-secondary);
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: border-color var(--transition-fast), background var(--transition-fast), color var(--transition-fast);
}

.oauth-icon svg {
  display: block;
  width: 20px;
  height: 20px;
}

.oauth-btn:hover {
  border-color: var(--color-primary);
  background: var(--color-primary-soft);
  color: var(--color-primary);
}

.init-warning {
  margin-top: 16px;
  padding: 10px 14px;
  background: var(--color-warning-glow);
  border: 1px solid var(--color-warning);
  color: var(--color-warning);
  border-radius: var(--radius-md);
  font-size: 13px;
  text-align: center;
}

.init-icon {
  display: inline-block;
  width: 16px;
  height: 16px;
  vertical-align: -3px;
  margin-right: 6px;
}

/* 右侧极简品牌阐述 */
.login-decoration {
  display: none;
}

.deco-logo {
  width: 56px;
  height: 56px;
  color: var(--color-primary);
  margin-bottom: 28px;
}

.deco-logo svg {
  width: 100%;
  height: 100%;
}

.deco-content h2 {
  font-family: Inter, 'PingFang SC', 'Microsoft YaHei', sans-serif;
  font-size: 34px;
  font-weight: 700;
  color: var(--text-primary);
  letter-spacing: 4px;
  margin-bottom: 12px;
}

.deco-tagline {
  color: var(--text-secondary);
  font-size: 15px;
  letter-spacing: 1px;
  margin-bottom: 40px;
}

.capability-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
}

.capability-tag {
  padding: 8px 16px;
  border: 1px solid var(--border-subtle);
  border-radius: 999px;
  background: var(--bg-elevated);
  color: var(--text-secondary);
  font-size: 13px;
}

/* 移动端适配 */
@media (max-width: 768px) {
  .login-wrapper {
    flex-direction: column;
    padding: 20px;
    gap: 24px;
  }

  .login-card {
    width: 100%;
    max-width: 400px;
    padding: 32px;
  }

  .login-decoration {
    display: none;
  }
}
</style>
