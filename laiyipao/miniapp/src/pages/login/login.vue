<template>
  <view class="page-root pct-h5-login">
    <view class="pad safe-bottom pct-h5-login__inner" :style="{ paddingTop: statusBarPad }">
      <!-- s1 §4.2：统一 H5 登录骨架（窄屏 480px 居中列、实底卡、48px 品牌标） -->
      <view class="pct-h5-login__brand">
        <view class="avatar" aria-hidden="true">炮</view>
        <view class="pct-h5-login__brand-text">
          <text class="nick">来一炮</text>
          <text class="dim">账号登录</text>
        </view>
      </view>
      <view class="pct-h5-login__head">
        <text class="pct-h5-login__title">欢迎回来</text>
        <text class="pct-h5-login__desc">使用测试账号登录：金币、关卡进度、专精与战报都记在这个账号上，换浏览器也不会丢。</text>
      </view>

      <!-- R5：轻量本机提示，不新增输入、不新增按钮、不打断登录提交 -->
      <view class="section-kicker r5-section r5-enter">
        <text class="section-kicker-cn">欢迎回来</text>
        <text class="section-kicker-en">LOCAL SESSION · RULE ENGINE</text>
      </view>
      <view class="r5-ai-note r5-enter" role="note">
        <text class="r3-ai-badge">AI</text>
        <view class="r5-note-body">
          <text class="r5-note-title">AI 本机提示</text>
          <text class="r5-note-text">{{ r5AiLogin.conclusion }}</text>
          <text class="r5-note-basis">依据：本机缓存 · 上次登录 · 更新于本次进入</text>
          <text class="r5-note-cta">登录后由首页 AI 卡承接 →</text>
        </view>
      </view>

      <view class="card pct-h5-login__card">
         <text class="card-title" style="text-align: left">账号</text>
        <input
          v-model="username"
          v-aria-native="'用户名'"
          aria-label="用户名"
          :aria-invalid="!!errMsg"
          :aria-describedby="'login-err'"
          class="inp"
          :class="{ 'input-error': !!errMsg }"
          type="text"
          placeholder="用户名"
          placeholder-class="ph"
          :disabled="submitting"
        />
        <view class="row" style="align-items: center; gap: 12rpx">
          <input
            v-model="password"
            v-aria-native="'口令'"
            aria-label="口令"
            :aria-invalid="!!errMsg"
            :aria-describedby="'login-err'"
            class="inp flex-1"
            :class="{ 'input-error': !!errMsg }"
            type="text"
            :password="!showPassword"
            placeholder="口令"
            placeholder-class="ph"
            :disabled="submitting"
            @confirm="submit"
          />
          <!-- 显示密码切换（2026-11-01 第 83 轮；R29 换成眼睛图标 + 更大点击区） -->
          <view
            class="pw-toggle"
            :class="{ on: showPassword }"
            style="flex-shrink: 0"
            role="button"
            tabindex="0"
            :aria-pressed="showPassword"
            :aria-label="showPassword ? '隐藏口令' : '显示口令'"
            @click="showPassword = !showPassword"
            @keydown.enter="showPassword = !showPassword"
            @keydown.space.prevent="showPassword = !showPassword"
          >
            <Icon :name="showPassword ? 'eye-off' : 'eye'" :size="36" />
            <text class="pw-toggle-label">{{ showPassword ? '隐藏' : '显示' }}</text>
          </view>
        </view>
        <!-- 第六批 R72：说明用户名来自本机回填，不是系统默认值 -->
        <text v-if="usernamePrefilled" class="dim" style="display: block; margin-bottom: 8rpx">
          已填入上次登录的用户名，可自行修改。
        </text>
        <!-- G116 输入状态清单 -->
        <view class="input-checks">
          <text v-for="c in inputChecks" :key="c.label" class="ic-item" :class="{ ok: c.ok }">
            {{ c.ok ? '✓' : '○' }} {{ c.label }}
          </text>
        </view>
        <!-- R81 空字段实时提示：按钮变暗的同时说明为什么 -->
        <text v-if="!username || !password" class="form-hint" role="status" aria-live="polite">请填写用户名与口令后可登录</text>
        <view
          class="btn btn-primary"
          :class="{ 'btn-dim': submitting || !username || !password }"
          role="button"
          tabindex="0"
          :aria-disabled="submitting || !username || !password"
          :aria-label="submitting ? '登录中' : '登录'"
          @click="submit"
          @keydown.enter="submit"
          @keydown.space.prevent="submit"
        >
          <view v-if="submitting" class="spinner" />
          {{ submitting ? '登录中…' : '登录' }}
        </view>
        <text v-if="errMsg" :key="errMsg" id="login-err" class="muted shake login-error" role="alert">
          {{ errMsg }}
        </text>
        <text class="dim" style="display: block; margin-top: 12rpx">
          登录后会自动载入你的构筑、关卡进度与战报。
        </text>
      </view>
    </view>
  </view>
</template>

<script setup lang="ts">
/**
 * 账号登录页。
 *
 * # 为什么需要它
 *
 * 游客通道给**每个浏览器/设备**一个独立账号，凭证存在 localStorage。
 * 对「随手玩两下」是合适的，对**测试环境**不合适：
 *
 *   - 测试数据散落在无数个游客号里，后台看到的是一堆孤立的号；
 *   - 换一个浏览器（或者清一次缓存）就是一个新号，
 *     「我刚打的关卡呢」变成一个无法解释的 bug；
 *   - 多人同时测时互相看不见对方的进度。
 *
 * 所以服务端加了 `POST /api/v1/auth/login`（用户名 + 口令），
 * 测试环境用一个**共享账号**，数据就聚在一处了。
 *
 * # 口令为什么不预填
 *
 * 预填口令等于把口令**打进前端产物** —— 那份产物是公开可下载的，
 * 于是运营超管的口令就公开了（而它同时是玩家测试账号的口令）。
 *
 * 所以这里只预填**用户名**（不是秘密，且省一次输入），口令由使用者输入。
 */
import { ref, computed } from 'vue'
import { onLoad } from '@dcloudio/uni-app'

import { useGameStore } from '@/store/game'
import { loadLastUsername } from '@/api/client'
import { useStatusBarPad } from '@/utils/statusBar'
import Icon from '@/components/Icon.vue'

const store = useGameStore()

/** 本页是 `navigationStyle: custom`：顶部避让只走这一种机制（2026-11-16）。 */
const { statusBarPad } = useStatusBarPad()

const username = ref('')
const password = ref('')
const errMsg = ref('')
const submitting = ref(false)
/** 显示密码（2026-11-01 新一轮第 83 轮）：避免长口令输错。 */
const showPassword = ref(false)

/** 第六批 R72：用户名是否由本机回填（避免玩家误以为是默认值）。 */
/** G116 输入状态清单：客观展示填写进度（不强判口令规则，避免误导已有账号登录）。 */
const inputChecks = computed(() => [
  { label: '用户名已填', ok: username.value.trim().length > 0 },
  { label: '口令已填', ok: password.value.length > 0 },
  { label: '可以登录', ok: username.value.trim().length > 0 && password.value.length > 0 },
])

const usernamePrefilled = ref(false)
/** R5：只依据本机缓存是否有上次登录用户名，编造关卡/得分属于假数据。 */
const r5AiLogin = computed(() => {
  const hasCache = usernamePrefilled.value || !!loadLastUsername()
  return {
    conclusion: hasCache
      ? '本机缓存有上次登录用户名；登录后首页会按当前构筑给出推进建议。'
      : '本机没有上次登录缓存；登录后首页会按当前构筑给出推进建议。',
  }
})

onLoad(() => {
  // 只回填用户名：口令不存、也不预填（见上方注释）。
  const last = loadLastUsername()
  usernamePrefilled.value = !!last
  username.value = last || 'admin'
})

async function submit(): Promise<void> {
  if (submitting.value) return
  if (!username.value || !password.value) {
    errMsg.value = '请填写用户名与口令'
    return
  }
  submitting.value = true
  errMsg.value = ''
  try {
    const ok = await store.loginWithPassword(username.value.trim(), password.value)
    if (!ok) {
      errMsg.value = store.loginError || '登录失败'
      return
    }
    password.value = ''
    // 登录页是闸门：登录成功后重置到首页栈，
    // 免得用户按返回键又回到这张登录页。
    uni.reLaunch({ url: '/pages/index/index' })
  } finally {
    submitting.value = false
  }
}
</script>

<style scoped>
/* R81 表单必填提示 */
.input-checks { display: flex; flex-wrap: wrap; gap: 12rpx; margin-bottom: 12rpx; }
.ic-item { font-size: 22rpx; color: var(--dim); }
.ic-item.ok { color: var(--ok); }

.form-hint {
  display: block;
  font-size: 22rpx;
  color: var(--warn);
  margin: 4rpx 0 12rpx;
}

/* R29 口令显隐：眼睛图标 + 足够大的点击盒 + 聚焦反馈 */
.pw-toggle {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 4rpx;
  padding: 12rpx 8rpx;
  border-radius: 10rpx;
  color: var(--muted);
}

.pw-toggle.on {
  color: var(--fire);
}

.pw-toggle-label {
  font-size: 22rpx;
}

/* s1 §4.2：统一 H5 登录骨架（品牌 48px、标题 20px、实底卡、触摸 ≥44px） */
.pct-h5-login__brand {
  display: flex;
  flex-direction: row;
  align-items: center;
  gap: 24rpx;
  margin-bottom: 48rpx;
}

.pct-h5-login__brand-text {
  display: flex;
  flex-direction: column;
  gap: 4rpx;
}

.avatar {
  width: 96rpx;
  height: 96rpx;
  border-radius: var(--pct-radius-md);
  background: var(--pct-accent-fill);
  color: var(--pct-on-accent);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 44rpx;
  font-weight: 800;
}

.nick {
  font-size: var(--pct-fs-lg);
  font-weight: 700;
  color: var(--pct-text-primary);
}

.pct-h5-login__head {
  display: flex;
  flex-direction: column;
  gap: 8rpx;
  margin-bottom: 32rpx;
}

.pct-h5-login__title {
  font-size: var(--pct-fs-lg);
  font-weight: 600;
  color: var(--pct-text-primary);
}

.pct-h5-login__desc {
  font-size: var(--pct-fs-xs);
  color: var(--pct-text-secondary);
  line-height: 1.5;
}

.pct-h5-login__card {
  padding: 48rpx 32rpx;
  border-radius: var(--pct-radius-lg);
  background: var(--pct-surface-solid);
}

.login-error {
  display: block;
  margin-top: 24rpx;
  font-size: var(--pct-fs-xs);
  color: var(--pct-danger);
}

.inp {
  display: block;
  min-height: 88rpx;
  height: auto;
  padding: 0 24rpx;
  margin-bottom: 32rpx;
  background: var(--panel-2);
  border: 1rpx solid var(--border);
  border-radius: 12rpx;
  font-size: 26rpx;
  color: var(--text);
}

/* R115 校验失败输入框红框 */
.input-error {
  border-color: var(--bad);
}


/*
 * 登录按钮保持可点击（仅视觉变灰）。
 *
 * 全局 `.btn-disabled` 带 `pointer-events: none` —— 口令未填时按钮挂上它，
 * 点击被 CSS 直接吞掉，`submit()` 里的空值校验（"请填写用户名与口令"）
 * 永远弹不出来，看起来像按钮坏了。这里改用纯视觉的 `btn-dim`：
 * 半透明提示"还没法提交"，但点击可达 submit()，由它给出具体提示。
 * 提交中防重入由 submit() 开头的 `if (submitting.value) return` 兜底。
 */
.btn-dim {
  opacity: 0.4;
}
</style>
