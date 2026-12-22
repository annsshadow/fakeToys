// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 路由级错误边界（t621）
 *
 * 11 个页面此前没有任何 ErrorBoundary：任一页面渲染期抛错（回执 JSON 形状
 * 异常、字段访问 undefined、第三方组件抛错）会冒泡到 React 根，整站白屏、
 * 侧栏导航一起消失，用户连返回首页都做不到。Suspense 只兜 lazy 加载，
 * 不兜渲染错误。本组件把异常收敛到内容区，保留导航与可恢复入口。
 */
import { Component, type ReactNode } from 'react'
import { Button, Result, Space, Typography } from 'antd'
import { useNavigate } from 'react-router-dom'

interface Props {
  children: ReactNode
}
interface State {
  error: Error | null
  retryKey: number
}

/** 函数子组件：借 useNavigate 提供「返回首页」（class 组件无法直接用 hook）。 */
function ErrorFallback({ error, onRetry }: { error: Error; onRetry: () => void }) {
  const navigate = useNavigate()
  return (
    <Result
      status="error"
      title="页面加载失败"
      subTitle="页面渲染时发生错误，您可以重试或返回首页。"
      extra={
        <Space>
          <Button type="primary" onClick={onRetry}>
            重试
          </Button>
          <Button onClick={() => navigate('/')}>返回首页</Button>
        </Space>
      }
    >
      <Typography.Paragraph type="secondary" data-testid="route-error-detail">
        {error.message}
      </Typography.Paragraph>
    </Result>
  )
}

export default class RouteErrorBoundary extends Component<Props, State> {
  state: State = { error: null, retryKey: 0 }

  static getDerivedStateFromError(error: Error): Partial<State> {
    return { error }
  }

  componentDidCatch() {
    // 错误信息已通过 state.error 展示给用户；此处不重复 console.error，
    // 避免把渲染期异常当作未捕获错误污染全局（测试里也不应产生 unhandled error）。
  }

  private handleRetry = () => {
    this.setState((prev) => ({ error: null, retryKey: prev.retryKey + 1 }))
  }

  render() {
    if (this.state.error) {
      return <ErrorFallback error={this.state.error} onRetry={this.handleRetry} />
    }
    // retryKey 变化让子树重新挂载，确保「重试」真正重新执行渲染而非复用旧 fiber。
    return <div key={this.state.retryKey}>{this.props.children}</div>
  }
}
