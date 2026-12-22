// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 框架无关入口（`@oa4rust/sdk/core`）。
 *
 * 本文件及其 re-export 的模块不 import vue / pinia / vue-router / vue-i18n，
 * 可被非 Vue 运行时（移动端 uni-app、Node 脚本、契约测试）安全使用。
 * 划分口径是机械的：只按「是否 import 框架」判定，不按业务模块。
 */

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
export { DEFAULT_LANDING, resolveLandingPath, resolveSafeRedirect } from './safeRedirect'
export {
  type BpmnCanvasDefinition,
  type BpmnCanvasEdge,
  type BpmnCanvasNode,
  exportBpmn,
  UnsupportedBpmnElementError,
} from './bpmn-export'
export { BpmnImportError, importBpmn } from './bpmn-import'
export type { OADesktop, OAUser, OAWebSocket, OrgGroup, SessionState } from './types'
export { OAWebSocketClient, setWebSocketBase, useWebSocket, type WebSocketMessage } from './websocket'
