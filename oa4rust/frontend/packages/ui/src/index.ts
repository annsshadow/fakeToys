// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import type { App } from 'vue'
import './theme/dark.css'
import './theme/tokens.css'
import './theme/modern.css'
import './theme/ai-tokens.css'
import './theme/table.css'
import './theme/list.css'
import './theme/button.css'

import AppShell from './components/AppShell.vue'
import LoginScreen from './components/LoginScreen.vue'
import OrganizationSelector from './components/OrganizationSelector.vue'
import OAuthCallback from './views/OAuthCallback.vue'

export type {
  OrganizationSelectorItem,
  OrganizationSelectorMode,
  OrganizationSelectorSearch,
  OrganizationSelectorType,
} from './components/organization-selector'
export {
  normalizeOrganizationSearchResponse,
  normalizeOrganizationSelectorItem,
  ORGANIZATION_SELECTOR_TYPES,
  organizationSelectorSearchPath,
  searchOrganizationSelector,
} from './components/organization-selector'

// Re-export components for tree-shaking
export { AppShell, LoginScreen, OAuthCallback, OrganizationSelector }

/** Install all UI components into a Vue app */
export function installO2Ui(app: App): void {
  app.component('O2AppShell', AppShell)
  app.component('O2LoginScreen', LoginScreen)
  app.component('O2OAuthCallback', OAuthCallback)
  app.component('O2OrganizationSelector', OrganizationSelector)
}
// PC 页面共享组件（o2 令牌单一来源）
export { default as PageHeader } from './components/PageHeader.vue'
export { default as NoticeBar } from './components/NoticeBar.vue'
export { default as SearchForm } from './components/SearchForm.vue'
export { default as EmptyState } from './components/EmptyState.vue'
export { default as DataTable } from './components/DataTable.vue'
export { default as ConfirmDialog } from './components/ConfirmDialog.vue'
export { default as FormDialog } from './components/FormDialog.vue'
export { default as Pagination } from './components/Pagination.vue'
export { default as AsyncState } from './components/AsyncState.vue'
export { default as StatusTag } from './components/StatusTag.vue'
export type { SearchField, TableColumn, FormField } from './components/sharedTypes'
export { formatTaskTitle } from './format'
