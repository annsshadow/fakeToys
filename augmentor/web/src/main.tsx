// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import React from 'react'
import ReactDOM from 'react-dom/client'
import { ConfigProvider } from 'antd'
import zhCN from 'antd/locale/zh_CN'
import App from './App'
import { installGlobalErrorGuard } from './globalErrorGuard'
import './index.css'

// t626：异步期全局兜底（unhandledrejection / error），与 ErrorBoundary 的渲染期兜底互补。
// 必须在任何业务代码之前注册，才能接住模块初始化阶段的失败；UI 提示统一走 antd message。
installGlobalErrorGuard()

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    {/* antd 内置文案（Popconfirm/Modal 的确定·取消、分页、空表）默认是英文 */}
    <ConfigProvider locale={zhCN}>
      <App />
    </ConfigProvider>
  </React.StrictMode>,
)
