<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="oauth-callback">
    <div class="callback-card glass-card">
      <div class="spinner-large"></div>
      <p class="callback-text">正在处理 {{ platform }} 登录...</p>
      <p v-if="error" class="error-text">{{ error }}</p>
      <router-link v-if="error" to="/login" class="back-link">返回登录</router-link>
    </div>
  </div>
</template>

<script setup lang="ts">
import { DEFAULT_LANDING, api } from '@oa4rust/sdk'
import { useSession } from '@oa4rust/sdk/vue'
import { onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'

const router = useRouter()
const route = useRoute()
const session = useSession()

const platform = ref((route.params.platform as string) || '第三方')
const error = ref('')

onMounted(async () => {
  const code = route.query.code as string
  const state = route.query.state as string
  if (!code || !state) {
    error.value = '缺少 OAuth 回调参数'
    return
  }

  try {
    const query = new URLSearchParams({ state })
    // 统一经 SDK 解析 /oa4rust-api 部署前缀，避免裸路径在生产子路径下 404。
    const response = await fetch(
      api.resolveDownloadUrl(
        `/authentication/oauth/login/${encodeURIComponent(platform.value)}/code/${encodeURIComponent(code)}?${query}`,
      ),
      { credentials: 'include' },
    )
    if (!response.ok) throw new Error(`OAuth 登录失败 (${response.status})`)

    await session.init(true)
    if (!session.isAuthenticated) throw new Error('OAuth 登录未建立会话')
    router.replace(DEFAULT_LANDING)
  } catch (e: unknown) {
    error.value = e instanceof Error ? e.message : 'OAuth 登录失败'
  }
})
</script>

<style scoped>
.oauth-callback {
  height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--bg-base);
}

.callback-card {
  padding: 48px 60px;
  text-align: center;
}

.spinner-large {
  width: 48px;
  height: 48px;
  border: 3px solid var(--border-subtle);
  border-top-color: var(--color-primary);
  border-radius: 50%;
  animation: spin 0.8s linear infinite;
  margin: 0 auto 20px;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

.callback-text {
  color: var(--text-secondary);
  font-size: 15px;
}

.error-text {
  color: var(--color-error);
  margin-top: 12px;
  font-size: 14px;
}

.back-link {
  display: inline-block;
  margin-top: 16px;
  color: var(--color-primary);
  font-size: 13px;
  text-decoration: none;
}

.back-link:hover {
  text-decoration: underline;
}
</style>
