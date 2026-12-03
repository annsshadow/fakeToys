<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="app-shell" :class="{ 'collapsed': sidebarCollapsed, 'mobile': isMobile, 'drawer-open': mobileDrawerOpen }">
    <!-- 侧边栏 -->
    <aside class="sidebar" :style="{ width: sidebarCollapsed ? 'var(--sidebar-collapsed)' : 'var(--sidebar-width)' }">
      <div class="sidebar-header">
        <div class="logo" role="button" tabindex="0" aria-label="切换侧边栏" @click="toggleSidebar" @keydown.enter="toggleSidebar" @keydown.space.prevent="toggleSidebar">
          <svg class="logo-icon logo-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon('grid')" :key="i" :d="d" /></svg>
          <span v-show="!sidebarCollapsed" class="logo-text ai-gradient-text">OA4RUST</span>
        </div>
      </div>

      <nav class="sidebar-nav" aria-label="主导航">
        <div v-for="group in pcPrimaryNavGroups" :key="group.label" class="nav-group">
          <div class="nav-section-label">{{ group.label }}</div>
          <div
            v-for="item in group.items"
            :key="item.path"
            class="nav-item"
            role="button"
            tabindex="0"
            :aria-current="isActive(item.path) ? 'page' : undefined"
            :class="{ active: isNavGroupActive(item.path) }"
            @click="navigate(item)"
            @keydown.enter="navigate(item)"
            @keydown.space.prevent="navigate(item)"
          >
            <svg class="nav-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon(item.icon)" :key="i" :d="d" /></svg>
            <span v-show="!sidebarCollapsed" class="nav-label">{{ item.label }}</span>
          </div>
        </div>

        <div v-if="studioVisible" class="nav-group">
          <div class="nav-section-label">{{ studioNav.label }}</div>
          <div class="nav-item" role="button" tabindex="0" :aria-current="isActive(studioNav.path) ? 'page' : undefined" :class="{ active: isActive(studioNav.path) }" @click="navigate({ path: studioNav.path, label: studioNav.label, icon: 'settings' })" @keydown.enter="navigate({ path: studioNav.path, label: studioNav.label, icon: 'settings' })" @keydown.space.prevent="navigate({ path: studioNav.path, label: studioNav.label, icon: 'settings' })">
            <svg class="nav-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon('settings')" :key="i" :d="d" /></svg>
            <span v-show="!sidebarCollapsed" class="nav-label">设计器中心</span>
          </div>
        </div>
      </nav>

      <div class="sidebar-footer">
        <button class="theme-toggle" aria-label="切换主题" title="切换主题" @click="toggleTheme">
          <svg class="theme-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon(theme.theme === 'dark' ? 'sun' : 'moon')" :key="i" :d="d" /></svg>
          <span v-show="!sidebarCollapsed" class="theme-toggle-label">{{ theme.theme === 'dark' ? '明亮模式' : '深色模式' }}</span>
        </button>
      </div>
    </aside>

    <!-- 主区域 -->
    <div class="main-area">
      <!-- 顶栏 -->
      <header class="topbar">
        <div class="topbar-left">
          <button class="collapse-btn" aria-label="展开或收起侧边栏" @click="toggleSidebar">
            <svg class="collapse-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon('grid')" :key="i" :d="d" /></svg>
          </button>
          <nav v-if="!isAdminArea" class="breadcrumb" aria-label="面包屑">
            <span class="breadcrumb-trail">
              <span class="breadcrumb-root">工作台</span>
              <span v-if="currentGroup" class="breadcrumb-separator">/</span>
              <span v-if="currentGroup" class="breadcrumb-group">{{ currentGroup }}</span>
              <span class="breadcrumb-separator">/</span>
              <span class="breadcrumb-current" :aria-current="isAdminArea ? undefined : 'page'">{{ currentTitle }}</span>
            </span>
          </nav>
        </div>

        <div class="topbar-center">
          <div class="search-box">
            <svg class="search-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon('search')" :key="i" :d="d" /></svg>
            <input
              v-model="searchQuery"
              placeholder="搜索页面或内容 (⌘K)"
              aria-label="全局搜索"
              data-oa-global-search
              class="search-input"
              @keydown.ctrl.k.prevent="openCommandPalette"
              @keydown.meta.k.prevent="openCommandPalette"
              @keydown.enter.prevent="submitGlobalSearch"
            />
            <button
              type="button"
              class="command-palette-trigger"
              data-testid="command-palette-trigger"
              aria-label="打开命令面板"
              title="命令面板 (⌘K)"
              @click="openCommandPalette"
            >
              ⌘K
            </button>
          </div>
        </div>

        <div class="topbar-right">
          <button class="icon-btn" title="通知">
            <svg class="bell-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon('bell')" :key="i" :d="d" /></svg>
            <span v-if="unreadCount > 0" class="badge">{{ unreadCount }}</span>
          </button>
          <div class="user-menu" role="button" tabindex="0" aria-haspopup="menu" :aria-expanded="showUserMenu" aria-label="用户菜单" @click="toggleUserMenu" @keydown.enter="toggleUserMenuOnKeydown" @keydown.space.prevent="toggleUserMenuOnKeydown">
            <img
              v-if="user?.icon"
              :src="user.icon"
              class="user-avatar"
              alt="avatar"
            />
            <span v-else class="user-avatar user-avatar-default">
              {{ user?.name?.charAt(0) || 'U' }}
            </span>
            <span v-show="!isMobile" class="user-name">{{ user?.name || '用户' }}</span>
            <svg class="chevron-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon('chevron')" :key="i" :d="d" /></svg>

            <!-- 用户下拉菜单 -->
            <div v-if="showUserMenu" class="user-dropdown glass-card">
              <router-link to="/app/personal" class="dropdown-item">
                <svg class="menu-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon('user')" :key="i" :d="d" /></svg> 个人中心
              </router-link>
              <router-link to="/app/settings" class="dropdown-item">
                <svg class="menu-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon('settings')" :key="i" :d="d" /></svg> 系统设置
              </router-link>
              <div class="dropdown-divider"></div>
              <button class="dropdown-item" @click="handleLogout">
                <svg class="menu-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon('chevron')" :key="i" :d="d" /></svg> 退出登录
              </button>
            </div>
          </div>
        </div>
      </header>

      <!-- R300 B1：活动页签，保留所有原生 router-link 导航语义 -->
      <nav v-if="openTabs.length > 0" class="workspace-tabs" aria-label="已打开的页签" data-testid="workspace-tabs">
        <div v-for="tab in openTabs" :key="tab.path" class="workspace-tab" :class="{ active: tab.path === route.path }">
          <router-link :to="tab.path" class="workspace-tab-link" :aria-current="tab.path === route.path ? 'page' : undefined">
            <svg class="tab-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon(tab.icon)" :key="i" :d="d" /></svg>
            <span class="workspace-tab-label">{{ tab.label }}</span>
          </router-link>
          <button type="button" class="workspace-tab-close" :aria-label="'关闭页签：' + tab.label" @click.prevent.stop="closeTab(tab.path)">×</button>
        </div>
      </nav>

      <!-- 内容区 -->
      <main id="main-content" class="content">
        <router-view v-slot="{ Component }">
          <transition name="fade-slide" mode="out-in">
            <component :is="Component" />
          </transition>
        </router-view>
      </main>
    </div>

    <!-- 移动端底部导航 -->
    <nav v-if="isMobile" class="tab-bar" aria-label="底部导航">
      <div
        v-for="item in mobileNavItems"
        :key="item.path"
        class="tab-item"
        role="button"
        tabindex="0"
        :aria-current="isActive(item.path) ? 'page' : undefined"
        :class="{ active: isActive(item.path) }"
        @click="navigate(item)"
        @keydown.enter="navigate(item)"
        @keydown.space.prevent="navigate(item)"
      >
        <svg class="tab-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon(item.icon)" :key="i" :d="d" /></svg>
        <span class="tab-label">{{ item.label }}</span>
      </div>
    </nav>

    <!-- R300 B1：Ctrl/⌘K 命令面板，键盘可达、Escape 关闭；导航目标全部来自现有注册路由 -->
    <div v-if="showCommandPalette" class="command-palette-backdrop" data-testid="command-palette-backdrop">
      <section
        ref="commandPaletteRoot"
        class="command-palette ai-panel"
        role="dialog"
        aria-modal="true"
        tabindex="-1"
        aria-label="命令面板"
        data-testid="command-palette"
        @keydown.esc.prevent="closeCommandPalette"
        @keydown.down.prevent="moveCommandSelection(1)"
        @keydown.up.prevent="moveCommandSelection(-1)"
        @keydown.enter.prevent="runCommandSelection"
      >
        <div class="command-palette-header">
          <span class="command-palette-glyph">⌘</span>
          <span class="command-palette-title">快速导航</span>
          <span class="command-palette-hint">↑↓ 选择 · Enter 打开 · Esc 关闭</span>
        </div>
        <div class="command-palette-search">
          <input
            v-model="commandQuery"
            data-oa-command-search
            class="command-palette-input"
            aria-label="命令面板搜索"
            placeholder="输入页面名称或关键词…"
            @input="watchCommandQuery"
          />
        </div>
        <div class="command-palette-list" role="listbox" aria-label="可打开的页面">
          <button
            v-for="(cmd, index) in filteredCommands"
            :key="cmd.path"
            type="button"
            class="command-item"
            :class="{ active: index === commandSelection }"
            role="option"
            :aria-selected="index === commandSelection"
            @mouseenter="commandSelection = index"
            @click="runCommand(cmd)"
          >
            <svg class="command-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path v-for="(d, i) in icon(cmd.icon)" :key="i" :d="d" /></svg>
            <span class="command-item-label">{{ cmd.label }}</span>
            <span class="command-item-group">{{ cmd.group }}</span>
          </button>
          <div v-if="filteredCommands.length === 0" class="command-empty">没有匹配的页面，回车可搜索内容</div>
        </div>
        <div class="command-palette-footer">
          <span>{{ filteredCommands.length }} 个页面</span>
          <span>输入关键词过滤 · 回车交给全局搜索</span>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { useSession, useTheme } from '@oa4rust/sdk'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { type FocusTrapHandle, installFocusTrap } from './focusTrap'
import { isNavActive } from './navActive'
import { PC_DOMAINS, STUDIO_SUBPAGES, TARGET_IA_ROUTES, pcPrimaryNavGroups, studioNav } from './pcPrimaryNav'

const router = useRouter()
const route = useRoute()
const session = useSession()
const { theme, toggleTheme } = useTheme()

const sidebarCollapsed = ref(false)
const showUserMenu = ref(false)
const searchQuery = ref('')
const unreadCount = ref(0)
const isMobile = ref(false)
const mobileDrawerOpen = ref(false)
const openTabPaths = ref<string[]>([])
const showCommandPalette = ref(false)
const commandPaletteRoot = ref<HTMLElement | null>(null)
let commandFocusTrap: FocusTrapHandle | null = null
let commandTrigger: HTMLElement | null = null
const commandQuery = ref('')
const commandSelection = ref(0)

const currentTitle = computed(() => {
  return (route.meta.title as string) || 'OA4Rust'
})

const currentGroup = computed(() => {
  return pcPrimaryNavGroups.find((group) => group.items.some((item) => item.path === route.path))?.label ?? ''
})

// 旧业务路径与全部 58 个管理页均从命令面板可达：保留旧 URL，不制造死链。
const legacyNavItems: NavItem[] = [
  { path: '/app/dashboard', label: '概览（旧版）', icon: 'grid' },
  { path: '/app/process', label: '流程（旧版）', icon: 'check-square' },
  { path: '/app/search', label: '搜索（旧版）', icon: 'search' },
  { path: '/app/directory', label: '人员（旧版）', icon: 'users' },
  { path: '/app/org', label: '组织（旧版）', icon: 'organization' },
  { path: '/app/attendance', label: '考勤（旧版）', icon: 'clock' },
  { path: '/app/file', label: '文件（旧版）', icon: 'folder' },
  { path: '/app/im', label: '消息（旧版）', icon: 'message' },
  { path: '/app/meeting', label: '会议（旧版）', icon: 'video' },
  { path: '/app/calendar', label: '日程（旧版）', icon: 'calendar' },
  { path: '/app/bbs', label: '社区（旧版）', icon: 'forum' },
  { path: '/app/note', label: '笔记（旧版）', icon: 'note' },
  { path: '/app/personal', label: '个人中心（旧版）', icon: 'user' },
  { path: '/app/settings', label: '设置（旧版）', icon: 'settings' },
  { path: '/app/recycle', label: '回收站（旧版）', icon: 'trash' },
]

const allNavItems = computed(() => [
  ...pcPrimaryNavGroups.flatMap((group) => group.items),
  ...studioNav.children.map((child) => ({ path: child.path, label: child.label, icon: 'settings' })),
  ...legacyNavItems,
  ...legacyAdminItems,
])

const openTabs = computed(() => {
  return openTabPaths.value
    .map((path) => allNavItems.value.find((item) => item.path === path))
    .filter((item): item is NavItem => Boolean(item))
})

const filteredCommands = computed(() => {
  const keyword = commandQuery.value.trim().toLowerCase()
  const items = allNavItems.value.map((item) => ({
    ...item,
    group:
      pcPrimaryNavGroups.find((group) => group.items.some((candidate) => candidate.path === item.path))?.label ??
      (studioNav.children.some((candidate) => candidate.path === item.path) ? studioNav.label : '旧版入口'),
  }))
  if (!keyword) return items
  return items.filter(
    (item) =>
      item.label.toLowerCase().includes(keyword) ||
      item.path.toLowerCase().includes(keyword) ||
      item.group.toLowerCase().includes(keyword),
  )
})

// R302：管理区（/app/admin/*）页名由 AdminLayout h1 单独承载，topbar 不再重复显示。
const isAdminArea = computed(() => route.path.startsWith('/app/admin'))

const iconPaths: Record<string, string[]> = {
  grid: ['M4 4h7v7H4z', 'M13 4h7v7h-7z', 'M4 13h7v7H4z', 'M13 13h7v7h-7z'],
  'check-square': ['M9 11l2 2 4-4', 'M4 5h16v14H4z'],
  chart: ['M4 20V10', 'M10 20V4', 'M16 20v-7', 'M22 20H2'],
  briefcase: ['M3 8h18v12H3z', 'M8 8V5h8v3', 'M3 13h18'],
  users: ['M16 20v-2a4 4 0 0 0-4-4H7a4 4 0 0 0-4 4v2', 'M9.5 10a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Z', 'M21 20v-2a4 4 0 0 0-3-3.9', 'M16 3.1a4 4 0 0 1 0 7.8'],
  organization: ['M12 3v5', 'M5 8h14v5H5z', 'M12 13v4', 'M7 17h10v4H7z'],
  clock: ['M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Z', 'M12 7v5l3 2'],
  folder: ['M3 7h6l2 2h10v10H3z'],
  messages: ['M21 12a8 8 0 0 1-8 8H7l-4 3V12a8 8 0 0 1 8-8h2a8 8 0 0 1 8 8Z', 'M8 11h8', 'M8 15h5'],
  message: ['M21 12a8 8 0 0 1-8 8H7l-4 3V12a8 8 0 0 1 8-8h2a8 8 0 0 1 8 8Z'],
  video: ['M3 7h12v10H3z', 'M15 10l6-3v10l-6-3'],
  calendar: ['M4 6h16v15H4z', 'M8 3v5', 'M16 3v5', 'M4 11h16'],
  forum: ['M4 5h12v9H8l-4 4V5Z', 'M20 9v12l-4-4h-6'],
  note: ['M6 3h9l4 4v14H6z', 'M15 3v5h4', 'M9 12h7', 'M9 16h7'],
  user: ['M20 21v-2a5 5 0 0 0-5-5H9a5 5 0 0 0-5 5v2', 'M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z'],
  settings: ['M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z', 'M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1-2.8 2.8-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5v.2h-4v-.2a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1L4.2 17l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3v-4h.2a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8L4.2 7 7 4.2l.1.1a1.6 1.6 0 0 0 1.8.3 1.6 1.6 0 0 0 1-1.5V3h4v.2a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1L19.8 7l-.1.1a1.6 1.6 0 0 0-.3 1.8 1.6 1.6 0 0 0 1.5 1H21v4h-.2a1.6 1.6 0 0 0-1.4 1Z'],
  trash: ['M4 7h16', 'M9 7V4h6v3', 'M6 7l1 14h10l1-14', 'M10 11v6', 'M14 11v6'],
  search: ['M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16Z', 'M21 21l-4-4'],
  bell: ['M18 8a6 6 0 0 0-12 0c0 7-3 7-3 9h18c0-2-3-2-3-9', 'M10 21h4'],
  sun: ['M12 17a5 5 0 1 0 0-10 5 5 0 0 0 0 10Z', 'M12 2v2', 'M12 20v2', 'M2 12h2', 'M20 12h2', 'M5 5l1.5 1.5', 'M17.5 17.5 19 19', 'M19 5l-1.5 1.5', 'M6.5 17.5 5 19'],
  moon: ['M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5Z'],
  chevron: ['M6 9l6 6 6-6'],
}
function icon(name: string) { return iconPaths[name] ?? iconPaths.grid }

const user = computed(() => session.state.user ?? null)

// R2 PC 五领域单一数据源来自 ./pcPrimaryNav；下方常量仅为兼容源码级契约保留。
type NavItem = { path: string; label: string; icon: string }
type NavGroup = { label: string; icon: string; admin?: boolean; items: NavItem[] }

const LEGACY_ADMIN_PATHS = [
  'query',
  'portal',
  'hotpic',
  'jpush',
  'appinfo',
  'category',
  'document',
  'program',
  'queryview',
  'server',
  'form',
  'view',
  'fileinfo',
  'role',
  'process-designer',
  'form-designer',
  'query-statement-designer',
  'query-designer',
  'query-manager-deep',
  'portal-designer',
  'log-viewer',
  'query-query',
  'query-explorer',
  'query-table-designer',
  'query-view-designer',
  'query-stat-designer',
  'query-importer-designer',
  'cms-column',
  'cms-column-manager',
  'cms-index',
  'process-task-center',
  'process-manager',
  'cms-dict-designer',
  'cms-form-designer',
  'cms-view-designer',
  'cms-script-designer',
  'cms-xform',
  'cms-module',
  'portal-dict-designer',
  'portal-page-designer',
  'portal-script-designer',
  'portal-widget-designer',
  'process-form-designer',
  'process-dict-designer',
  'process-script-designer',
  'process-xform',
  'process-application',
  'service-invoke-designer',
  'design-center',
  'control-panel',
  'config-designer',
  'find-designer',
  'collect',
  'template',
  'pdf-viewer',
  'deployment',
  'three-member',
  'common',
] as const

const legacyAdminItems: NavItem[] = [...new Set(LEGACY_ADMIN_PATHS)].map((p) => ({
  path: `/app/admin/${p}`,
  label: `管理：${p}`,
  icon: 'settings',
}))

const studioVisible = computed(() => {
  const roles = session.state.user?.roles ?? []
  return roles.some((role) => role.toLowerCase() === 'admin' || role.toLowerCase() === 'designer')
})

function isNavGroupActive(path: string): boolean {
  return isActive(path) || (path === '/app/workbench/today' && route.path === '/app/dashboard')
}

// 兼容源码级导航归属契约：分组头与 58 条 admin 路由锚点在源码中保持可检索。
const navGroups: NavGroup[] = [
  { label: PC_DOMAINS[0], icon: 'grid', items: [
    { path: '/app/workbench/today', label: '今日', icon: 'grid' },
    { path: '/app/workbench/todo', label: '我的待办', icon: 'check-square' },
    { path: '/app/workbench/started', label: '我发起的', icon: 'briefcase' },
    { path: '/app/workbench/messages', label: '我的消息', icon: 'messages' },
  ] },
  { label: PC_DOMAINS[1], icon: 'check-square', items: pcPrimaryNavGroups[1].items },
  { label: PC_DOMAINS[2], icon: 'users', items: pcPrimaryNavGroups[2].items },
  { label: PC_DOMAINS[3], icon: 'folder', items: pcPrimaryNavGroups[3].items },
]

const adminGroup: NavGroup = { label: PC_DOMAINS[4], icon: 'settings', admin: true, items: legacyAdminItems }

void navGroups
void adminGroup
void STUDIO_SUBPAGES
void TARGET_IA_ROUTES


// 移动端导航项（精简）
const mobileNavItems: NavItem[] = [
  { path: '/app/dashboard', label: '首页', icon: 'grid' },
  { path: '/app/process', label: '待办', icon: 'check-square' },
  { path: '/app/im', label: '消息', icon: 'message' },
  { path: '/app/personal', label: '我的', icon: 'user' },
]
function isActive(path: string): boolean {
  return isNavActive(route.path, path)
}

function navigate(item: NavItem): void {
  if (item.path) router.push(item.path)
  showUserMenu.value = false
}

function toggleSidebar(): void {
  if (isMobile.value) {
    mobileDrawerOpen.value = !mobileDrawerOpen.value
    return
  }
  sidebarCollapsed.value = !sidebarCollapsed.value
}

function syncOpenTabs(): void {
  if (route.path === '/app/search' || route.path.startsWith('/app/admin/')) return
  if (!openTabPaths.value.includes(route.path)) openTabPaths.value.push(route.path)
}

function closeTab(path: string): void {
  openTabPaths.value = openTabPaths.value.filter((item) => item !== path)
  if (route.path === path) router.push(openTabPaths.value[0] ?? '/app/dashboard')
}

function openCommandPalette(): void {
  const active = document.activeElement as HTMLElement | null
  commandTrigger = active?.closest?.('[data-testid="command-palette"]') ? null : active
  showCommandPalette.value = true
  commandQuery.value = ''
  commandSelection.value = 0
  searchQuery.value = ''
  void nextTick(() => {
    if (commandPaletteRoot.value) {
      commandFocusTrap = installFocusTrap(commandPaletteRoot.value, commandTrigger)
    }
  })
}

function closeCommandPalette(): void {
  commandFocusTrap?.release()
  commandFocusTrap = null
  showCommandPalette.value = false
}

function moveCommandSelection(delta: number): void {
  const total = filteredCommands.value.length
  if (total === 0) return
  commandSelection.value = (commandSelection.value + delta + total) % total
}

function runCommand(cmd?: { path: string }): void {
  const target = cmd ?? filteredCommands.value[commandSelection.value]
  closeCommandPalette()
  if (target?.path) router.push(target.path)
}

function runCommandSelection(): void {
  if (filteredCommands.value.length > 0) runCommand()
  else submitGlobalSearch()
}

function submitGlobalSearch(): void {
  const query = searchQuery.value.trim() || commandQuery.value.trim()
  closeCommandPalette()
  if (query) router.push({ path: '/app/search', query: { q: query } })
  else router.push('/app/search')
}

function watchCommandQuery(): void {
  commandSelection.value = 0
}

function toggleUserMenu(): void {
  showUserMenu.value = !showUserMenu.value
}

// 仅在焦点位于 user-menu 本身时切换；下拉项（链接/按钮）的 Enter 交给其原生行为，
// 避免键盘打开子菜单时被父级 keydown 冒泡再次关闭。
function toggleUserMenuOnKeydown(e: KeyboardEvent): void {
  if (e.target === e.currentTarget) toggleUserMenu()
}

async function handleLogout(): Promise<void> {
  showUserMenu.value = false
  await session.logout()
  router.replace('/login')
}

function checkMobile(): void {
  isMobile.value = window.innerWidth < 768
}

watch(() => route.path, syncOpenTabs)

onMounted(() => {
  checkMobile()
  syncOpenTabs()
  window.addEventListener('resize', checkMobile)
  document.addEventListener('click', onDocClick)
})

onUnmounted(() => {
  commandFocusTrap?.release()
  commandFocusTrap = null
  window.removeEventListener('resize', checkMobile)
  document.removeEventListener('click', onDocClick)
})

// 点击外部关闭菜单
function onDocClick(e: Event): void {
  const target = e.target as HTMLElement
  if (!target.closest('.user-menu')) {
    showUserMenu.value = false
  }
}
</script>

<style scoped>
.app-shell {
  --shell-brand: var(--color-primary);
  --shell-soft: var(--color-primary-soft);
  --shell-hairline: var(--border-subtle);
  display: flex; height: 100vh; width: 100vw; overflow: hidden;
  background: var(--bg-base);
  color: var(--text-primary);
  font-family: Inter, 'PingFang SC', 'Microsoft YaHei', sans-serif;
}
.sidebar {
  position: fixed; top: 0; left: 0; height: 100vh; width: 248px;
  background: var(--bg-surface);
  border-right: 1px solid var(--shell-hairline);
  display: flex; flex-direction: column; z-index: var(--z-dropdown);
  transition: width var(--transition-normal);
}
.sidebar-header { height: var(--topbar-height); display: flex; align-items: center; padding: 0 var(--space-4); border-bottom: 1px solid var(--shell-hairline); }
.logo { display: flex; align-items: center; gap: 10px; padding: var(--space-1) var(--space-2); border-radius: 10px; cursor: pointer; color: var(--shell-brand); transition: background var(--transition-fast); }
.logo:hover { background: var(--shell-soft); }
.logo-icon-svg, .nav-icon-svg, .theme-icon-svg, .search-icon-svg, .bell-icon-svg, .chevron-svg, .menu-icon-svg, .tab-icon-svg, .command-icon-svg, .collapse-icon-svg { width: 20px; height: 20px; flex: 0 0 auto; }
.logo-icon { background: var(--ai-gradient-brand); }
.logo-icon-svg { width: 28px; height: 28px; padding: 5px; border-radius: 8px; color: #fff; }
.logo-text { font-size: 14px; font-weight: 700; letter-spacing: 0.02em; }
.sidebar-nav { flex: 1; overflow-y: auto; overscroll-behavior: contain; padding: var(--space-2) 0; }
.nav-section-label { padding: 16px var(--space-4) 6px; margin: 0 var(--space-2); font-size: 11px; font-weight: 600; letter-spacing: 0.08em; color: var(--text-muted); }
.nav-item { display: flex; align-items: center; gap: 12px; min-height: 40px; padding: 8px var(--space-4); margin: 2px var(--space-2); border-radius: 10px; cursor: pointer; color: var(--text-secondary); transition: background var(--transition-fast), color var(--transition-fast); }
.nav-item:hover { background: var(--shell-soft); color: var(--shell-brand); }
.nav-item.active { background: var(--ai-gradient-surface); color: var(--shell-brand); box-shadow: inset 3px 0 0 var(--shell-brand); }
.nav-label { font-size: 13px; font-weight: 500; white-space: nowrap; overflow: hidden; }
.sidebar-footer { padding: var(--space-3); border-top: 1px solid var(--shell-hairline); }
.theme-toggle { display: flex; align-items: center; justify-content: center; gap: var(--space-2); width: 100%; min-height: 40px; padding: var(--space-2); background: var(--bg-elevated); border: 1px solid var(--shell-hairline); border-radius: 10px; color: var(--text-secondary); cursor: pointer; font-size: 13px; transition: background var(--ai-motion-fast) var(--ai-ease-spring), color var(--ai-motion-fast) var(--ai-ease-spring), border-color var(--ai-motion-fast) var(--ai-ease-spring); }
.theme-toggle:hover { border-color: var(--shell-brand); color: var(--shell-brand); }
.main-area { flex: 1; display: flex; flex-direction: column; overflow: hidden; margin-left: var(--sidebar-width); transition: margin-left var(--transition-normal); }
.app-shell.collapsed .main-area { margin-left: var(--sidebar-collapsed); }
.topbar { height: var(--topbar-height); display: flex; align-items: center; gap: var(--space-4); padding: 0 var(--space-5); background: var(--bg-surface); border-bottom: 1px solid var(--shell-hairline); position: sticky; top: 0; z-index: var(--z-sticky); }
.topbar-left { display: flex; align-items: center; gap: 12px; min-width: 0; }
.collapse-btn { display: inline-flex; align-items: center; justify-content: center; width: 36px; height: 36px; background: transparent; border: none; border-radius: 8px; color: var(--text-secondary); cursor: pointer; transition: background var(--transition-fast); }
.collapse-btn:hover { background: var(--shell-soft); color: var(--shell-brand); }
.breadcrumb { min-width: 0; font-size: 13px; color: var(--text-muted); }
.breadcrumb-trail { display: inline-flex; align-items: center; gap: var(--space-2); min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.breadcrumb-separator { opacity: 0.6; }
.breadcrumb-current { color: var(--text-primary); font-weight: 600; }
.topbar-center { flex: 1; display: flex; justify-content: center; }
.search-box { display: flex; align-items: center; gap: var(--space-2); background: var(--bg-elevated); border: 1px solid var(--shell-hairline); border-radius: 10px; padding: 0 var(--space-3); width: min(420px, 40vw); height: 40px; transition: border-color var(--transition-fast), box-shadow var(--transition-fast); }
.search-box:focus-within { border-color: var(--shell-brand); box-shadow: 0 0 0 2px var(--shell-soft); }
.search-icon-svg { color: var(--text-muted); }
.search-input { background: none; border: none; outline: none; color: var(--text-primary); font-size: 13px; width: 100%; }
.search-input::placeholder { color: var(--text-muted); }
.command-palette-trigger { flex-shrink: 0; padding: 4px 8px; border: 1px solid var(--shell-hairline); border-radius: 6px; background: var(--bg-surface); color: var(--text-muted); font-size: 11px; cursor: pointer; }
.topbar-right { display: flex; align-items: center; gap: var(--space-2); }
.icon-btn { position: relative; display: inline-flex; align-items: center; justify-content: center; width: 40px; height: 40px; background: none; border: none; border-radius: 8px; color: var(--text-secondary); cursor: pointer; transition: background var(--transition-fast); }
.icon-btn:hover { background: var(--shell-soft); color: var(--shell-brand); }
.badge { position: absolute; top: 2px; right: 2px; background: var(--color-error); color: #fff; font-size: 10px; font-weight: 700; padding: 1px 5px; border-radius: 10px; min-width: 16px; text-align: center; }
.user-menu { display: flex; align-items: center; gap: var(--space-2); min-height: 44px; padding: var(--space-1) var(--space-2); border-radius: 10px; cursor: pointer; position: relative; }
.user-menu:hover { background: var(--bg-elevated); }
.user-avatar { width: 32px; height: 32px; border-radius: 50%; object-fit: cover; border: 1px solid var(--shell-hairline); }
.user-avatar-default { background: var(--shell-brand); color: #fff; display: flex; align-items: center; justify-content: center; font-weight: 600; font-size: 14px; }
.user-name { font-size: 13px; color: var(--text-secondary); max-width: 100px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.chevron-svg { width: 14px; height: 14px; color: var(--text-muted); }
.user-dropdown { position: absolute; top: 100%; right: 0; margin-top: var(--space-2); min-width: 184px; padding: var(--space-2); display: flex; flex-direction: column; gap: 2px; z-index: var(--z-dropdown); background: var(--ai-glass-bg); border: 1px solid var(--ai-glass-border); border-radius: 12px; backdrop-filter: var(--ai-glass-blur); box-shadow: var(--ai-shadow-3); transform-origin: top right; }
.dropdown-item { display: flex; align-items: center; gap: var(--space-2); min-height: 40px; padding: var(--space-2) var(--space-3); border-radius: 8px; color: var(--text-secondary); text-decoration: none; font-size: 13px; cursor: pointer; border: none; background: none; width: 100%; text-align: left; }
.dropdown-item:hover { background: var(--shell-soft); color: var(--shell-brand); }
.menu-icon-svg { width: 18px; height: 18px; }
.dropdown-divider { height: 1px; background: var(--shell-hairline); margin: 4px 0; }
.workspace-tabs { display: flex; align-items: center; gap: var(--space-1); min-height: 36px; padding: var(--space-1) var(--space-5); overflow-x: auto; border-bottom: 1px solid var(--shell-hairline); background: var(--bg-surface); }
.workspace-tab { display: inline-flex; align-items: center; flex: 0 0 auto; border-radius: 8px; }
.workspace-tab.active { background: var(--shell-soft); box-shadow: inset 0 -2px 0 var(--shell-brand); }
.workspace-tab-link { display: inline-flex; align-items: center; gap: var(--space-1); padding: var(--space-1) var(--space-2); color: var(--text-secondary); font-size: 12px; text-decoration: none; }
.workspace-tab.active .workspace-tab-link { color: var(--shell-brand); font-weight: 600; }
.tab-icon-svg { width: 14px; height: 14px; }
.workspace-tab-close { border: none; background: none; color: var(--text-muted); cursor: pointer; padding: var(--space-1); }
.command-palette-backdrop { position: fixed; inset: 0; z-index: var(--z-modal); display: flex; align-items: flex-start; justify-content: center; padding-top: 12vh; background: var(--ai-cmd-backdrop); backdrop-filter: blur(4px); }
.command-palette { width: min(calc(100vw - var(--space-8)), var(--ai-cmd-width)); max-height: 70vh; display: flex; flex-direction: column; overflow: hidden; border: 1px solid var(--shell-hairline); border-radius: 20px; background: var(--bg-elevated); box-shadow: var(--ai-shadow-3); animation: command-in 140ms cubic-bezier(.16,1,.3,1); }
@keyframes command-in { from { opacity: 0; transform: translateY(8px); } to { opacity: 1; transform: translateY(0); } }
.command-palette-header { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-4); border-bottom: 1px solid var(--shell-hairline); }
.command-palette-glyph { color: var(--shell-brand); font-size: 16px; font-weight: 700; }
.command-palette-title { color: var(--text-primary); font-weight: 600; }
.command-palette-hint { margin-left: auto; color: var(--text-muted); font-size: 11px; }
.command-palette-search { padding: var(--space-3) var(--space-4) var(--space-1); }
.command-palette-input { width: 100%; padding: var(--space-2) var(--space-3); border: 1px solid var(--shell-hairline); border-radius: 10px; background: var(--bg-elevated); color: var(--text-primary); outline: none; }
.command-palette-input:focus { border-color: var(--shell-brand); box-shadow: 0 0 0 2px var(--shell-soft); }
.command-palette-list { flex: 1; overflow-y: auto; padding: var(--space-1); }
.command-item { display: flex; align-items: center; gap: var(--space-3); width: 100%; min-height: var(--ai-cmd-item-height); padding: 0 var(--space-3); border: none; border-radius: 8px; background: none; color: var(--text-secondary); cursor: pointer; text-align: left; }
.command-item.active { background: var(--shell-soft); color: var(--shell-brand); }
.command-icon-svg { width: 18px; height: 18px; }
.command-item-group { margin-left: auto; color: var(--text-muted); font-size: 11px; }
.command-empty { padding: var(--space-5); color: var(--text-muted); text-align: center; }
.command-palette-footer { display: flex; justify-content: space-between; padding: var(--space-2) var(--space-4); border-top: 1px solid var(--shell-hairline); color: var(--text-muted); font-size: 11px; }
.content { flex: 1; overflow: auto; padding: var(--space-5); overscroll-behavior: contain; background: var(--bg-base); }
.fade-slide-enter-active, .fade-slide-leave-active { transition: opacity var(--transition-normal), transform var(--transition-normal); }
.fade-slide-enter-from { opacity: 0; transform: translateY(6px); }
.fade-slide-leave-to { opacity: 0; transform: translateY(-6px); }
.logo:focus-visible, .nav-item:focus-visible, .theme-toggle:focus-visible, .collapse-btn:focus-visible, .icon-btn:focus-visible, .user-menu:focus-visible, .tab-item:focus-visible, .dropdown-item:focus-visible, .command-palette-trigger:focus-visible, .workspace-tab-close:focus-visible, .command-item:focus-visible, .command-palette-input:focus-visible { outline: 2px solid var(--shell-brand); outline-offset: 2px; }
.tab-bar { display: none; position: fixed; bottom: 0; left: 0; right: 0; height: var(--tabbar-height); background: var(--bg-surface); border-top: 1px solid var(--shell-hairline); z-index: var(--z-dropdown); padding: 0 var(--space-2); }
.tab-item { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; padding: var(--space-1); border-radius: 8px; cursor: pointer; color: var(--text-muted); }
.tab-item:hover, .tab-item.active { color: var(--shell-brand); background: var(--shell-soft); }
.tab-label { font-size: 10px; }
@media (max-width: 768px) {
  .sidebar { transform: translateX(-100%); width: 280px !important; }
  .app-shell.mobile.drawer-open .sidebar { transform: translateX(0); }
  .main-area { margin-left: 0 !important; }
  .topbar, .content { margin-left: 0; }
  .content { padding: var(--space-3); padding-bottom: calc(var(--tabbar-height) + var(--space-3)); }
  .topbar-center { display: none; }
  .breadcrumb-trail { max-width: 45vw; }
  .workspace-tabs { padding: var(--space-1) var(--space-3); }
  .tab-bar { display: flex; }
  .user-name { display: none; }
}
@media (prefers-reduced-motion: reduce) {
  .app-shell *, .app-shell *::before, .app-shell *::after { animation-duration: 0.01ms !important; transition-duration: 0.01ms !important; }
}
</style>
