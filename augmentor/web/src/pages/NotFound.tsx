// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 404 兜底页（t121）
 *
 * 没有 catch-all 时，/does-not-exist、/index.html、/versions/v_1 这类地址在
 * 内容区渲染成**空白**，侧栏还高亮着上一个菜单项，用户分不清是加载中、白屏
 * 还是地址错了（t114 审计：中 1，App.tsx:149-161 无守卫）。这里给一个可读的
 * 404：说清是什么地址、给两条出路（回首页 / 去仪表盘）。
 */
import { Button, Result, Space, Typography } from 'antd'
import { useLocation, useNavigate } from 'react-router-dom'

export default function NotFound() {
  const navigate = useNavigate()
  const location = useLocation()
  return (
    <div className="pct-error-state" role="alert">
      <Result
        status="404"
        title="页面不存在"
        subTitle="地址可能拼错了，或者这个页面已经不在了。"
        extra={
          <Space>
            <Button type="primary" onClick={() => navigate('/')}>
              返回首页
            </Button>
            <Button onClick={() => navigate('/dashboard')}>打开仪表盘</Button>
          </Space>
        }
      >
        <Typography.Paragraph type="secondary" data-testid="not-found-path">
          你访问的是：{location.pathname}
        </Typography.Paragraph>
      </Result>
    </div>
  )
}
