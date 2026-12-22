// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R195 UI 包事件监听器生命周期契约：登录页 resize 监听器必须成对注册/解绑。
 *
 * 缺陷证据（改前）：LoginScreen.vue 在 onMounted 用匿名内联箭头函数注册 window
 * resize，onBeforeUnmount 从不解绑；路由组件反复进入会累积永久监听器（捕获 canvasRef）
 * 造成内存泄漏 + resize 多余回调。
 *
 * 收口：从源码文本断言（readFileSync + 正则比对 add/remove 处理器）改为 jsdom 真挂载
 * 行为断言——spy window/document 的 add/removeEventListener，真实 mount → unmount 组件，
 * 断言 resize/visibilitychange 监听器在卸载时按**同一函数引用**解绑。这直接验证运行时
 * 无泄漏，比源码正则更贴近用户实际经历；且能证明"具名稳定引用"（add 与 remove 是同一函数）
 * 而无需读源码文本。
 */
// @vitest-environment jsdom
import { createApp, nextTick, type App } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

// LoginScreen 依赖 SDK/router/session/canvas；这些与生命周期监听无关，全部 stub 掉。
vi.mock('@oa4rust/sdk', () => ({
  resolveLandingPath: () => '/',
  resolveSafeRedirect: () => '/',
}))
vi.mock('@oa4rust/sdk/vue', () => ({ useSession: () => ({ state: { user: null } }) }))
vi.mock('vue-router', () => ({
  useRouter: () => ({ push: () => {}, replace: () => {} }),
  useRoute: () => ({ query: {}, params: {} }),
}))

type Listener = EventListenerOrEventListenerObject
const added = { resize: [] as Listener[], visibilitychange: [] as Listener[] }
const removed = { resize: [] as Listener[], visibilitychange: [] as Listener[] }

let app: App | null = null
let host: HTMLDivElement | null = null

async function mountLogin() {
  const { default: LoginScreen } = await import('./LoginScreen.vue')
  host = document.createElement('div')
  document.body.appendChild(host)
  app = createApp(LoginScreen)
  app.config.warnHandler = () => {}
  app.mount(host)
  await nextTick()
}

function unmountLogin() {
  app?.unmount()
  app = null
  host?.remove()
  host = null
}

beforeEach(() => {
  added.resize = []; added.visibilitychange = []
  removed.resize = []; removed.visibilitychange = []
  // canvas 2d 上下文在 jsdom 下返回 null；粒子动画会调用 getContext('2d')，stub 成 no-op 对象避免抛错。
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({
    setTransform: () => {}, clearRect: () => {}, beginPath: () => {}, moveTo: () => {},
    lineTo: () => {}, stroke: () => {}, fillRect: () => {}, arc: () => {}, fill: () => {},
  } as unknown as CanvasRenderingContext2D)
  vi.stubGlobal('requestAnimationFrame', () => 1)
  vi.stubGlobal('cancelAnimationFrame', () => {})

  vi.spyOn(window, 'addEventListener').mockImplementation((type: string, fn: Listener) => {
    if (type === 'resize') added.resize.push(fn)
    if (type === 'visibilitychange') added.visibilitychange.push(fn)
  })
  vi.spyOn(window, 'removeEventListener').mockImplementation((type: string, fn: Listener) => {
    if (type === 'resize') removed.resize.push(fn)
  })
  vi.spyOn(document, 'addEventListener').mockImplementation((type: string, fn: Listener) => {
    if (type === 'visibilitychange') added.visibilitychange.push(fn)
  })
  vi.spyOn(document, 'removeEventListener').mockImplementation((type: string, fn: Listener) => {
    if (type === 'visibilitychange') removed.visibilitychange.push(fn)
  })
})

afterEach(() => {
  unmountLogin()
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

describe('LoginScreen resize 监听器生命周期（真挂载可观察行为）', () => {
  it('① onMounted 注册一个具名稳定的 resize 监听器（可解绑的函数引用）', async () => {
    await mountLogin()
    expect(added.resize.length, 'onMounted 应注册一个 resize 监听器').toBe(1)
    expect(typeof added.resize[0], '处理器必须是可解绑的函数引用').toBe('function')
  })

  it('② onBeforeUnmount 按同一引用解绑 resize 监听器（运行时无累积）', async () => {
    await mountLogin()
    const registered = added.resize[0]
    unmountLogin()
    expect(removed.resize.length, '卸载应解绑 resize').toBe(1)
    expect(removed.resize[0], '解绑的必须是注册时的同一函数引用').toBe(registered)
  })

  it('③ visibilitychange 监听器同样成对注册/解绑（同引用）', async () => {
    await mountLogin()
    const registered = added.visibilitychange[0]
    expect(added.visibilitychange.length, '应注册 visibilitychange 监听器').toBe(1)
    unmountLogin()
    expect(removed.visibilitychange.length, '卸载应解绑 visibilitychange').toBe(1)
    expect(removed.visibilitychange[0]).toBe(registered)
  })

  it('④ 反复 mount/unmount 不累积监听器（每次注册的都独立解绑）', async () => {
    for (let round = 0; round < 3; round++) {
      added.resize = []; added.visibilitychange = []
      removed.resize = []; removed.visibilitychange = []
      await mountLogin()
      const r = added.resize[0]
      const v = added.visibilitychange[0]
      unmountLogin()
      expect(removed.resize[0]).toBe(r)
      expect(removed.visibilitychange[0]).toBe(v)
    }
  })
})
