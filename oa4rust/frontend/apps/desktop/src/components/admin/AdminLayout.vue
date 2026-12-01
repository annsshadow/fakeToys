<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="admin-layout ai-b5-shell">
    <nav class="admin-sidebar" aria-label="管理区导航">
      <div class="admin-sidebar-header">
        <span class="admin-sidebar-icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Z"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1-2.8 2.8-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.6V21h-4v-.1a1.7 1.7 0 0 0-1-1.6 1.7 1.7 0 0 0-1.9.3l-.1.1L4.2 17l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.6-1H3v-4h.1a1.7 1.7 0 0 0 1.6-1 1.7 1.7 0 0 0-.3-1.9L4.2 7 7 4.2l.1.1a1.7 1.7 0 0 0 1.9.3A1.7 1.7 0 0 0 10 3V3h4v.1a1.7 1.7 0 0 0 1 1.6 1.7 1.7 0 0 0 1.9-.3l.1-.1L19.8 7l-.1.1a1.7 1.7 0 0 0-.3 1.9 1.7 1.7 0 0 0 1.6 1H21v4h-.1a1.7 1.7 0 0 0-1.5 1Z"/></svg></span>
        <span class="admin-sidebar-title">系统管理</span>
      </div>
      <div class="admin-nav-search">
        <input v-model="navQuery" type="search" aria-label="搜索管理功能" placeholder="搜索全部管理功能（⌘K）…" class="admin-search-input" />
        <span class="admin-nav-hint">⌘K 全局索引</span>
      </div>
      <div v-for="group in adminNavGroups" :key="group.label" class="admin-nav-group" v-show="filteredGroups.includes(group)">
        <button type="button" class="admin-nav-group-label" :aria-expanded="isGroupOpen(group)" @click="toggleGroup(group)">
          <span class="admin-nav-group-icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path v-for="(d, i) in groupIconPaths[group.icon] ?? groupIconPaths.default" :key="i" :d="d" /></svg></span>
          <span class="admin-nav-group-name">{{ group.label }}</span>
          <span class="admin-nav-group-count">{{ group.items.length }}</span>
          <svg class="admin-nav-chevron" :class="{ open: isGroupOpen(group) }" viewBox="0 0 24 24" aria-hidden="true"><path d="m9 18 6-6-6-6" /></svg>
        </button>
        <router-link
          v-for="item in group.items"
          v-show="isItemVisible(group, item)"
          :key="item.path"
          :to="item.path"
          class="admin-nav-item"
          :class="{ active: isActive(item.path) }"
          :aria-current="isActive(item.path) ? 'page' : undefined"
        >
          <span class="admin-nav-icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path v-for="(d, i) in itemIconPaths[item.icon] ?? itemIconPaths.default" :key="i" :d="d" /></svg></span>
          <span class="admin-nav-label">{{ item.label }}</span>
        </router-link>
        <button v-if="isGroupOpen(group) && !navQuery.trim() && group.items.length > itemLimit" type="button" class="admin-nav-more" @click="expandGroup(group)">
          + 展开其余 {{ group.items.length - itemLimit }} 项 · ⌘K 搜全部
        </button>
      </div>
    </nav>

    <div class="admin-main">
      <header class="admin-header">
        <div class="admin-breadcrumb">
          <router-link to="/app/admin/control-panel" class="admin-breadcrumb-link">系统管理</router-link>
          <span class="admin-breadcrumb-sep">/</span>
          <span class="admin-breadcrumb-group">{{ currentGroupLabel }}</span>

        </div>
        <h1 v-if="!hideTitle" class="admin-title ai-gradient-text">{{ pageTitle }}</h1>
      </header>
      <div class="admin-content">
        <router-view />
      </div>
    </div>
  </div>
</template>

<script lang="ts">
/**
 * R298 页面标题隐藏开关：自带大标题的管理页 inject 该 key 并将 Ref 置 true，
 * AdminLayout 即隐藏自身 h1；默认 false，既有页面行为不变。
 */
export { ADMIN_LAYOUT_HIDE_TITLE } from './adminInjection'
</script>

<script setup lang="ts">
import { isNavActive } from '@oa4rust/ui/components/navActive'
import { computed, inject, provide, ref } from 'vue'
import { ADMIN_HIDE_PAGE_TITLE, ADMIN_LAYOUT_HIDE_TITLE } from './adminInjection'
import { useRoute } from 'vue-router'
import { adminNavGroups } from './adminNav'

const route = useRoute()
const navQuery = ref('')

const groupIconPaths: Record<string, string[]> = {
  default: ['M4 6h16M4 12h16M4 18h16'],
  '⚙': ['M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Z', 'M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1-2.8 2.8-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.6V21h-4v-.1a1.7 1.7 0 0 0-1-1.6 1.7 1.7 0 0 0-1.9.3l-.1.1L4.2 17l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.6-1H3v-4h.1a1.7 1.7 0 0 0 1.6-1 1.7 1.7 0 0 0-.3-1.9L4.2 7 7 4.2l.1.1a1.7 1.7 0 0 0 1.9.3A1.7 1.7 0 0 0 10 3V3h4v.1a1.7 1.7 0 0 0 1 1.6 1.7 1.7 0 0 0 1.9-.3l.1-.1L19.8 7l-.1.1a1.7 1.7 0 0 0-.3 1.9 1.7 1.7 0 0 0 1.6 1H21v4h-.1a1.7 1.7 0 0 0-1.5 1Z'],
}
const itemIconPaths: Record<string, string[]> = {
  default: ['M4 6h16M4 12h16M4 18h16'],
}
const filteredGroups = computed(() => {
  const q = navQuery.value.trim().toLowerCase()
  if (!q) return adminNavGroups
  return adminNavGroups.filter((group) => group.items.some((item) => item.label.toLowerCase().includes(q) || item.path.toLowerCase().includes(q)))
})

// 视觉整改：按对象域折叠索引，每组默认最多 8 项；其余经"展开"或全局 Cmd+K 检索。
const ITEM_LIMIT = 8
const itemLimit = ITEM_LIMIT
const expandedGroups = ref<Set<string>>(new Set())
const showAllGroups = ref<Set<string>>(new Set())

function isGroupOpen(group: { label: string; items: { path: string }[] }): boolean {
  if (navQuery.value.trim()) return true
  if (expandedGroups.value.has(group.label)) return true
  return group.items.some((item) => isNavActive(route.path, item.path))
}

function toggleGroup(group: { label: string }): void {
  const next = new Set(expandedGroups.value)
  if (next.has(group.label)) next.delete(group.label)
  else next.add(group.label)
  expandedGroups.value = next
}

function isItemVisible(group: { label: string; items: unknown[] }, item: unknown): boolean {
  if (!isGroupOpen(group)) return false
  const target = item as { label: string; path: string }
  const q = navQuery.value.trim().toLowerCase()
  if (q) return target.label.toLowerCase().includes(q) || target.path.toLowerCase().includes(q)
  if (showAllGroups.value.has(group.label)) return true
  return group.items.indexOf(item) < ITEM_LIMIT
}

function expandGroup(group: { label: string }): void {
  showAllGroups.value = new Set(showAllGroups.value).add(group.label)
}

function isActive(path: string): boolean {
  return isNavActive(route.path, path)
}

const pageTitle = computed<string>(() => (route.meta.title as string | undefined) ?? '系统管理')

const currentGroupLabel = computed<string>(() => {
  const group = adminNavGroups.find((g) => g.items.some((item) => isNavActive(route.path, item.path)))
  return group?.label ?? '概览'
})

// 允许更上层统一控制，也向子路由提供开关；默认不隐藏标题。
const inheritedHideTitle = inject(ADMIN_LAYOUT_HIDE_TITLE, undefined)
const hideTitle = inheritedHideTitle ?? ref(false)
provide(ADMIN_LAYOUT_HIDE_TITLE, hideTitle)

// R300：全局默认隐藏 AdminPageHeader 标题/副标题，仅保留本布局 h1 作为唯一页标题；页面如需显式显示可 inject 后改 ref(false)。
provide(ADMIN_HIDE_PAGE_TITLE, ref(true))
</script>

<style scoped>
.admin-layout.ai-b5-shell { display: flex; gap: var(--space-4); align-items: flex-start; min-height: 100%; background: var(--canvas); border-radius: var(--radius-lg); }
.admin-sidebar { position: sticky; top: 0; width: 248px; flex-shrink: 0; max-height: calc(100vh - var(--topbar-height) - var(--space-8)); overflow-y: auto; padding: var(--space-3); background: var(--surface); border: 1px solid var(--hairline); border-radius: var(--radius-lg); }
.admin-sidebar-header { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-3); font-weight: 600; color: var(--text-primary); }
.admin-sidebar-icon svg { width: 20px; height: 20px; fill: none; stroke: var(--brand); stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.admin-nav-search { padding: var(--space-2) var(--space-1); }
.admin-search-input { width: 100%; box-sizing: border-box; padding: var(--space-2) var(--space-3); border: 1px solid var(--hairline); border-radius: var(--radius-md); background: var(--surface-2); color: var(--text-primary); font-size: 12px; outline: none; }
.admin-search-input:focus { border-color: var(--brand); box-shadow: 0 0 0 2px var(--brand-soft); }
.admin-nav-group { margin-top: var(--space-3); }
.admin-nav-hint { display: block; padding: 0 var(--space-1); font-size: 10px; color: var(--text-muted); }
.admin-nav-group-label { display: flex; width: 100%; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-3); border: 0; background: transparent; font-size: 12px; color: var(--text-muted); text-align: left; cursor: pointer; border-radius: var(--radius-md); transition: background var(--ai-motion-fast) var(--ai-ease-spring), color var(--ai-motion-fast) var(--ai-ease-spring); }
.admin-nav-group-label:hover { background: var(--bg-subtle); color: var(--text-primary); }
.admin-nav-group-name { flex: 1; }
.admin-nav-group-count { font-size: 10px; color: var(--text-muted); font-variant-numeric: tabular-nums; }
.admin-nav-chevron { width: 14px; height: 14px; flex-shrink: 0; fill: none; stroke: currentColor; stroke-width: 2; transition: transform var(--ai-motion-fast) var(--ai-ease-spring); }
.admin-nav-chevron.open { transform: rotate(90deg); }
.admin-nav-more { width: 100%; padding: var(--space-2) var(--space-3); border: 0; background: transparent; color: var(--brand); font-size: 10px; text-align: left; cursor: pointer; border-radius: var(--radius-md); }
.admin-nav-more:hover { background: var(--bg-subtle); }
.admin-nav-group-icon svg { width: 16px; height: 16px; fill: none; stroke: var(--text-muted); stroke-width: 1.8; }
.admin-nav-item { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-3); border-radius: var(--radius-md); color: var(--text-secondary); text-decoration: none; transition: background var(--transition-fast) var(--ease-out), color var(--transition-fast); }
.admin-nav-item:hover { background: var(--bg-subtle); color: var(--text-primary); }
.admin-nav-item.active { background: var(--bg-subtle); color: var(--text-primary); border: 1px solid var(--hairline); box-shadow: inset 2px 0 0 var(--brand); }
.admin-nav-icon svg { width: 16px; height: 16px; flex-shrink: 0; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.admin-nav-label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.admin-main { flex: 1; min-width: 0; }
.admin-header { margin-bottom: var(--space-4); }
.admin-breadcrumb { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-1) var(--space-2); border-radius: var(--radius-md); font-size: 12px; color: var(--text-muted); background: var(--surface-2); }
.admin-breadcrumb-link { color: var(--text-muted); text-decoration: none; }
.admin-breadcrumb-link:hover { color: var(--brand); }
.admin-breadcrumb-current { color: var(--text-secondary); }
.admin-title.ai-gradient-text { margin: var(--space-2) 0 0; font-size: 20px; font-weight: 600; color: transparent; background: var(--ai-gradient-text); -webkit-background-clip: text; background-clip: text; letter-spacing: -0.01em; transition: opacity var(--ai-motion-fast) var(--ai-ease-spring); }
@media (max-width: 768px) { .admin-layout { flex-direction: column; } .admin-sidebar { position: static; width: 100%; max-height: none; } }
</style>
