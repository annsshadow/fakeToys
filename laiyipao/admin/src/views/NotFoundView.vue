<script setup lang="ts">
import { useRouter } from 'vue-router'

const router = useRouter()
</script>

<template>
  <div class="pct-not-found">
    <div class="pct-error-state" role="alert">
      <div class="pct-error-state__glyph pct-error-state__glyph--danger" aria-hidden="true">404</div>
      <div class="pct-error-state__title">页面不存在</div>
      <p class="pct-error-state__desc">你访问的地址没有对应页面，请返回数据看板继续操作。</p>
      <div class="pct-error-state__actions">
        <el-button type="primary" aria-label="返回数据看板" @click="router.push('/admin/dashboard')">
          返回数据看板
        </el-button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.pct-not-found {
  display: flex;
  justify-content: center;
  padding: var(--pct-space-10) var(--pct-space-6);
}
</style>
