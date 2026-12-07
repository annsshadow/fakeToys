<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="studio-hub ai-page" data-testid="studio-hub-view">
    <header class="studio-hero ai-panel glass-card">
      <h1>设计器中心</h1>
      <p>受控入口聚合，按权限开放流程、表单、查询、门户、内容与配置六类设计器。</p>
    </header>

    <section class="glass-card studio-overview" role="region" aria-label="设计器概览">
      <h2>设计器概览</h2>
      <p>设计器中心是受控入口，面向已授权的管理员与设计人员；入口可见性由侧栏权限统一控制。</p>
      <p v-if="!hasSession" role="alert" class="sh-state sh-alert">当前会话未识别到用户身份，无法确认是否具备设计器授权；入口可见性以侧栏权限为准。</p>
    </section>

    <section class="glass-card studio-entry" role="region" aria-label="设计器入口">
      <h2>设计器入口</h2>
      <p v-if="!studioNav.children.length" role="status" class="sh-state">暂无可用的设计器入口</p>
      <ul v-else class="sh-cards">
        <li v-for="child in studioNav.children" :key="child.key" class="sh-card">
          <router-link :to="child.path" :aria-label="child.label">
            <span class="sh-card-label">{{ child.label }}</span>
            <span class="sh-card-path">{{ child.path }}</span>
          </router-link>
        </li>
      </ul>
    </section>

    <section class="glass-card studio-back" role="region" aria-label="返回工作台">
      <h2>返回工作台</h2>
      <p>需要查看待办与流程进度，请返回今日工作台。</p>
      <router-link to="/app/workbench/today">返回工作台 →</router-link>
    </section>
  </div>
</template>

<script setup lang="ts">
import { useSession } from '@oa4rust/sdk'
import { computed } from 'vue'
import { studioNav } from '../ia/pcDomains'

const session = useSession()
const hasSession = computed(() => Boolean(session.state.user))
</script>

<style scoped>
.studio-hub { padding: 20px; max-width: 1180px; margin: 0 auto; }
.studio-hero { padding: 20px 24px; margin-bottom: 18px; }
.studio-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.studio-hero p { margin: 0; opacity: .8; }
.glass-card { padding: 16px; margin-bottom: 18px; border-radius: 10px; }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.sh-state { padding: 12px; opacity: .8; }
.sh-alert { color: #b42318; }
.sh-cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 12px; list-style: none; padding: 0; margin: 0; }
.sh-card { border: 1px solid rgba(127,127,127,.25); border-radius: 8px; padding: 12px 14px; }
.sh-card a { text-decoration: none; color: inherit; }
.sh-card-label { display: block; font-weight: 600; }
.sh-card-path { display: block; opacity: .7; font-size: .85rem; margin-top: 4px; }
</style>
