// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

export {
  ApiClient,
  ApiError,
  type ApiRequestOptions,
  type ApiResponse,
  AuthenticationError,
  extractErrorMessage,
  api,
  isRequestCancelled,
  type PagedResponse,
  PermissionError,
  type QueryOptions,
  RequestCancelledError,
} from './api'
export { createOAApp } from './app'
export { getLocale, registerMessages, type SupportedLocale, setLocale, useI18n, useI18nInstance } from './i18n'
export { useRouter } from './router'
export { DEFAULT_LANDING, resolveLandingPath, resolveSafeRedirect } from './safeRedirect'
export { useSession, useSessionStore } from './session'
export { createThemeProvider, type ThemeMode, useTheme } from './theme'
export type { OADesktop, OAUser, OAWebSocket, OrgGroup, SessionState } from './types'
export { OAWebSocketClient, setWebSocketBase, useWebSocket, type WebSocketMessage } from './websocket'
export { defineWidget, getAllWidgets, type WidgetDefinition } from './widget'
