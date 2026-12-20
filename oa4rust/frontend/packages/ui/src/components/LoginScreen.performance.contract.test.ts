// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * L1 性能契约：登录页粒子背景不得在低端设备上退化为逐帧 CPU 多边形绘制。
 *
 * t846：原文件对 LoginScreen.vue 做源码正则。现在真挂载组件，用可记录的 2d context
 * 与 rAF 桩观察一帧的真实调用：
 *   ① 粒子数封顶 ≤80（arc 调用数）；
 *   ② 连线数封顶 LINE_LIMIT（stroke 调用数，粒子重合时应为 60 而不是 3160）；
 *   ③ canvas 宽高按 devicePixelRatio 缩放且 dpr 封顶 2，并 setTransform；
 *   ④ 页面隐藏时取消 rAF（visibilitychange + document.hidden）。
 * ⑤ UnoCSS 是构建期配置、无运行时对象，保留源码断言：preflight 不得注入远程字体 URL。
 */
import { createApp, nextTick } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('vue-router', () => ({
  useRouter: () => ({ push: vi.fn() }),
  useRoute: () => ({ query: {} }),
}))
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ login: vi.fn() }),
}))

interface FrameCalls {
  arcs: number
  strokes: number
  transforms: number[][]
}

const calls: FrameCalls = { arcs: 0, strokes: 0, transforms: [] }
const rafCallbacks = new Map<number, () => void>()
let nextRafId = 0
const requestAnimationFrameStub = vi.fn()
const cancelAnimationFrameStub = vi.fn()
let app: ReturnType<typeof createApp> | null = null

function fakeContext(): CanvasRenderingContext2D {
  const ctx = {
    clearRect(): void {},
    beginPath(): void {},
    arc(): void { calls.arcs++ },
    fill(): void {},
    moveTo(): void {},
    lineTo(): void {},
    stroke(): void { calls.strokes++ },
    setTransform(...args: number[]): void { calls.transforms.push(args) },
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 0,
  }
  return ctx as unknown as CanvasRenderingContext2D
}

async function mountLogin(): Promise<void> {
  const { default: LoginScreen } = await import('./LoginScreen.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  app = createApp(LoginScreen)
  app.config.warnHandler = () => {}
  app.mount(host)
  await nextTick()
}

/** 跑一帧动画（挂载时 animate() 已同步跑过一帧，这里只测下一帧）。 */
function runNextFrame(): void {
  calls.arcs = 0
  calls.strokes = 0
  calls.transforms = []
  const entry = rafCallbacks.entries().next().value as [number, () => void] | undefined
  expect(entry, '应已调度下一帧').toBeTruthy()
  const [id, cb] = entry as [number, () => void]
  rafCallbacks.delete(id)
  cb()
}

beforeEach(() => {
  calls.arcs = 0
  calls.strokes = 0
  calls.transforms = []
  rafCallbacks.clear()
  nextRafId = 0
  requestAnimationFrameStub.mockReset()
  cancelAnimationFrameStub.mockClear()
  cancelAnimationFrameStub.mockImplementation((id: number) => { rafCallbacks.delete(id) })
  Object.defineProperty(window, 'innerWidth', { value: 2000, configurable: true })
  Object.defineProperty(window, 'innerHeight', { value: 2000, configurable: true })
  Object.defineProperty(window, 'devicePixelRatio', { value: 1, configurable: true })
  requestAnimationFrameStub.mockImplementation((cb: FrameRequestCallback) => {
    const id = ++nextRafId
    rafCallbacks.set(id, () => cb(0))
    return id
  })
  vi.stubGlobal('requestAnimationFrame', requestAnimationFrameStub)
  vi.stubGlobal('cancelAnimationFrame', cancelAnimationFrameStub)
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext')
    .mockImplementation(() => fakeContext())
})

afterEach(async () => {
  app?.unmount()
  app = null
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  await nextTick()
  document.body.innerHTML = ''
})

describe('登录页粒子背景与字体加载性能（L1）', () => {
  it('粒子数显式封顶（≤80），避免高分辨率屏幕粒子数膨胀', async () => {
    await mountLogin()
    runNextFrame()
    // 2000×2000 / 15000 ≈ 266，未封顶时会画 266 个粒子
    expect(calls.arcs).toBe(80)
  })

  it('粒子连线循环存在 skip/上限，杜绝无界 O(n²)', async () => {
    vi.spyOn(Math, 'random').mockReturnValue(0.5) // 所有粒子重合 → 任意两点距离 0
    await mountLogin()
    runNextFrame()
    // 80 个粒子两两配对共 3160 条，未封顶时 stroke 会是 3160
    expect(calls.strokes).toBe(60)
  })

  it('画布尺寸按 devicePixelRatio 缩放并封顶，且存在 setTransform', async () => {
    Object.defineProperty(window, 'devicePixelRatio', { value: 3, configurable: true })
    await mountLogin()
    const canvas = document.querySelector('canvas') as HTMLCanvasElement
    // dpr 封顶 2：2000 × 2，而不是 2000 × 3
    expect(canvas.width).toBe(4000)
    expect(canvas.height).toBe(4000)
    expect(calls.transforms[0]).toEqual([2, 0, 0, 2, 0, 0])
  })

  it('document visibilitychange 时暂停粒子动画', async () => {
    await mountLogin()
    expect(rafCallbacks.size, '挂载后应已调度帧').toBe(1)
    Object.defineProperty(document, 'hidden', { value: true, configurable: true })
    document.dispatchEvent(new Event('visibilitychange'))
    expect(cancelAnimationFrameStub).toHaveBeenCalledTimes(1)
    expect(cancelAnimationFrameStub).toHaveBeenCalledWith(1)
    Object.defineProperty(document, 'hidden', { value: false, configurable: true })
  })

  it('页面从后台恢复后重新启动动画，且只保留一个循环', async () => {
    await mountLogin()
    expect(rafCallbacks.size).toBe(1)
    const scheduledAfterMount = requestAnimationFrameStub.mock.calls.length

    Object.defineProperty(document, 'hidden', { value: true, configurable: true })
    document.dispatchEvent(new Event('visibilitychange'))
    expect(rafCallbacks.size, '隐藏后不应还有待执行帧').toBe(0)

    Object.defineProperty(document, 'hidden', { value: false, configurable: true })
    document.dispatchEvent(new Event('visibilitychange'))
    expect(requestAnimationFrameStub.mock.calls.length, '恢复后应重新调度').toBe(scheduledAfterMount + 1)
    expect(rafCallbacks.size, '恢复后只能有一个动画循环').toBe(1)

    runNextFrame()
    expect(rafCallbacks.size, '跑一帧后仍只有一个循环').toBe(1)

    document.dispatchEvent(new Event('visibilitychange'))
    expect(rafCallbacks.size, '重复恢复事件不应重复启动').toBe(1)
  })

  it('UnoCSS 不注入远程 Google Fonts 外链（无新依赖，系统字体栈回退）', async () => {
    // 保留源码断言：unocss.config.ts 是构建期配置，没有可挂载的运行时对象；
    // 断言文本本身已是格式无关的（整个文件不得出现该域名）。
    const { readFileSync } = await import('node:fs')
    const { resolve } = await import('node:path')
    const uno = readFileSync(resolve(import.meta.dirname, '../../src/unocss.config.ts'), 'utf8')
    expect(uno).not.toMatch(/fonts\.googleapis\.com/)
  })
})
