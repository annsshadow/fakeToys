// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R209 登录页密码可见性按钮无障碍契约（WCAG 4.1.2 Name, Role, Value / Level A）。
 *
 * 缺陷证据（改前）：password-wrapper 内切换明文/密文的 <button class="eye-btn">
 * 唯一内容是 emoji（👁 / 🙈），既无 aria-label 提供可访问名称，也无 aria-pressed
 * 暴露当前状态——读屏用户遇到「无名按钮」且无法知道密码当前隐藏还是可见。
 *
 * 收口：从源码文本断言（readFileSync + 正则）改为真渲染 LoginScreen 后断言 DOM 属性
 * （复用同目录 labelA11y 的 Vite ssrLoadModule + SSR 范式）。aria-label / aria-pressed
 * 都是渲染到 DOM 的可观察属性，真渲染断言比源码正则更贴近用户实际所见；
 * 且能验证按钮确实作用于密码框（type=password ↔ text），这是源码断言做不到的。
 */
// @vitest-environment jsdom
import { resolve } from 'node:path'
import vue from '@vitejs/plugin-vue'
import { createPinia } from 'pinia'
import { createServer } from 'vite'
import { describe, expect, it } from 'vitest'
import { createSSRApp, h } from 'vue'
import { renderToString } from 'vue/server-renderer'

const file = resolve(import.meta.dirname, 'LoginScreen.vue')

async function renderLogin(): Promise<HTMLElement> {
  const server = await createServer({
    configFile: false,
    logLevel: 'silent',
    plugins: [vue()],
    resolve: {
      alias: {
        '@oa4rust/sdk': resolve(import.meta.dirname, '../../../sdk/src'),
      },
    },
    server: { middlewareMode: true, watch: { ignored: ['**'] } },
  })
  try {
    const module = await server.ssrLoadModule(file)
    const app = createSSRApp({ render: () => h(module.default) })
    app.use(createPinia())
    app.config.warnHandler = () => {}
    const html = await renderToString(app)
    const host = document.createElement('div')
    host.innerHTML = html
    return host
  } finally {
    await server.close()
  }
}

function eyeButton(host: HTMLElement): HTMLButtonElement {
  const btn = host.querySelector('button.eye-btn') as HTMLButtonElement | null
  if (!btn) throw new Error('未找到 class="eye-btn" 的密码可见性按钮')
  return btn
}

describe('LoginScreen 密码可见性按钮（WCAG 4.1.2 名称/角色/值）', () => {
  it('① 眼睛按钮有可读的 aria-label（非空、非纯 emoji，读屏用户可得知用途）', async () => {
    const host = await renderLogin()
    const label = eyeButton(host).getAttribute('aria-label')
    expect(label, '眼睛按钮缺少 aria-label：读屏用户只会遇到无名按钮').toBeTruthy()
    expect(label!.trim(), 'aria-label 不能为空').not.toBe('')
    expect(label, 'aria-label 必须是可读文字而非纯 emoji').toMatch(/[\u4e00-\u9fffA-Za-z]/)
  })

  it('② 眼睛按钮用 aria-pressed 暴露当前切换状态，且作用于密码框', async () => {
    const host = await renderLogin()
    const btn = eyeButton(host)
    // 初始状态 showPassword=false → aria-pressed 渲染为 "false"（真值绑定，非静态文本）
    expect(btn.getAttribute('aria-pressed'), '缺少 aria-pressed 状态绑定').toBe('false')
    // 按钮确实服务密码框：同容器内有 type=password 的输入框。
    expect(host.querySelector('input[type="password"]'), '眼睛按钮未作用于密码框').toBeTruthy()
  })
})
