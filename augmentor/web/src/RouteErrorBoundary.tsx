// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 路由级错误边界（t621，t121 修「重试」）
 *
 * 11 个页面此前没有任何 ErrorBoundary：任一页面渲染期抛错（回执 JSON 形状
 * 异常、字段访问 undefined、第三方组件抛错）会冒泡到 React 根，整站白屏、
 * 侧栏导航一起消失，用户连返回首页都做不到。Suspense 只兜 lazy 加载，
 * 不兜渲染错误。本组件把异常收敛到内容区，保留导航与可恢复入口。
 *
 * t121：lazy chunk 拉取失败（断网 / 发布后旧 chunk 被清）时，React.lazy 会把
 * rejection 缓存在模块级，重挂载子树拿到的还是同一份失败结果 ⇒ 旧的「清 error
 * + 换 key 重挂载」永远恢复不了。重试改为**整页重载**：只有完整刷新才会重新
 * 发起 chunk 请求。
 */
import { Component, type ReactNode } from 'react'
import { Button, Result, Space, Typography } from 'antd'
import { useNavigate } from 'react-router-dom'
import { reloadPage } from './lib/reloadPage'

interface Props {
  children: ReactNode
}
interface State {
  error: Error | null
}

/** 函数子组件：借 useNavigate 提供「返回首页」（class 组件无法直接用 hook）。 */
function ErrorFallback({ error, onRetry }: { error: Error; onRetry: () => void }) {
  const navigate = useNavigate()
  return (
    <div className="pct-error-state" role="alert">
      <Result
        status="error"
        title="页面加载失败"
        subTitle="页面渲染或资源加载时发生错误。重试会整页刷新；仍失败请检查网络或稍后再试。"
        extra={
          <Space>
            <Button type="primary" aria-label="重试" onClick={onRetry}>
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
    </div>
  )
}

export default class RouteErrorBoundary extends Component<Props, State> {
  state: State = { error: null }

  static getDerivedStateFromError(error: Error): Partial<State> {
    return { error }
  }

  componentDidCatch() {
    // 错误信息已通过 state.error 展示给用户；此处不重复 console.error，
    // 避免把渲染期异常当作未捕获错误污染全局（测试里也不应产生 unhandled error）。
  }

  // lazy chunk 的失败被模块级缓存，重挂载救不回来 ⇒ 只有整页重载会重新拉取。
  private handleRetry = () => {
    reloadPage()
  }

  render() {
    if (this.state.error) {
      return <ErrorFallback error={this.state.error} onRetry={this.handleRetry} />
    }
    return this.props.children
  }
}
