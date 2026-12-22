// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment node
/**
 * OAWebSocketClient 单测：用 FakeWebSocket 替代全局 WebSocket，钉死
 * P5 IM 协议语义——下行信封（sender/room）合并、$all 广播、非 JSON 回退、
 * 房间/ presence 上行帧形状，以及 send 仅在 OPEN 时发出的门控。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { addImListener, OAWebSocketClient, setWebSocketBase, useWebSocket } from './websocket'

class FakeWebSocket {
  static readonly OPEN = 1
  static instances: FakeWebSocket[] = []
  url: string
  readyState = 3
  sent: string[] = []
  onopen: (() => void) | null = null
  onmessage: ((ev: { data: string }) => void) | null = null
  onclose: (() => void) | null = null
  onerror: ((ev: unknown) => void) | null = null

  constructor(url: string) {
    this.url = url
    FakeWebSocket.instances.push(this)
  }

  send(data: string): void {
    this.sent.push(data)
  }

  close(): void {
    this.readyState = 3
  }

  // test helpers
  simulateOpen(): void {
    this.readyState = FakeWebSocket.OPEN
    this.onopen?.()
  }

  simulateMessage(raw: string): void {
    this.onmessage?.({ data: raw })
  }
}

let client: OAWebSocketClient

beforeEach(() => {
  FakeWebSocket.instances = []
  vi.stubGlobal('WebSocket', FakeWebSocket)
  vi.stubGlobal('window', { location: { protocol: 'https:', host: 'oa.example' } })
  // R135：把 jitter 固定在上界（random=1），退避序列变成 3s/6s/12s/24s/30s，可确定断言。
  vi.spyOn(Math, 'random').mockReturnValue(1)
  client = new OAWebSocketClient()
})

afterEach(async () => {
  client.close()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

async function openClient(): Promise<FakeWebSocket> {
  const p = client.connect()
  const ws = FakeWebSocket.instances[0]
  ws.simulateOpen()
  await p
  return ws
}

describe('connect', () => {
  it('builds the wss URL from the page origin and resolves on open', async () => {
    const p = client.connect()
    const ws = FakeWebSocket.instances[0]
    expect(ws.url).toBe('wss://oa.example/ws/realtime')
    ws.simulateOpen()
    await p
    expect(client.connected).toBe(true)
  })

  it('an already-open client resolves immediately without a new socket', async () => {
    await openClient()
    client.connect()
    expect(FakeWebSocket.instances).toHaveLength(1)
  })

  it('close() drops the connection state', async () => {
    await openClient()
    client.close()
    expect(client.connected).toBe(false)
  })
})

describe('dedicated room channel URL', () => {
  it('builds a room-scoped wss URL from the custom path (IM 专属房间频道)', async () => {
    const room = new OAWebSocketClient('/ws/realtime/room/conv-9')
    const p = room.connect()
    const ws = FakeWebSocket.instances[0]
    expect(ws.url).toBe('wss://oa.example/ws/realtime/room/conv-9')
    ws.simulateOpen()
    await p
    expect(room.connected).toBe(true)
  })
})

describe('downstream message dispatch', () => {
  it('merges the envelope sender/room into the dispatched data (IM 消息可归因)', async () => {
    await openClient()
    const seen: unknown[] = []
    client.on('im_create', (d) => seen.push(d))
    FakeWebSocket.instances[0].simulateMessage(
      JSON.stringify({ type: 'im_create', data: { body: 'hi' }, sender: 'u-1', room: 'conv-9', timestamp: 1700000000 }),
    )
    expect(seen).toEqual([{ body: 'hi', sender: 'u-1', room: 'conv-9' }])
  })

  it('a $all listener is notified for every event with its event name', async () => {
    await openClient()
    const seen: unknown[] = []
    client.on('$all', (d) => seen.push(d))
    FakeWebSocket.instances[0].simulateMessage(JSON.stringify({ type: 'notification', data: { x: 1 } }))
    expect(seen[0]).toEqual({ event: 'notification', data: { x: 1 } })
  })

  it('a single downstream frame notifies a $all listener exactly once with the merged envelope', async () => {
    // dispatch() 内部已按约定广播 $all({event,data})；onmessage 又显式 dispatch('$all', msg.data)，
    // 于是每一帧会让 $all 监听触发 3 次：正确信封、裸 data、误导性的 $all 事件名。
    // $all 监听（全局审计/未读计数等）会把一帧当三帧处理，重复计入。
    await openClient()
    const seen: unknown[] = []
    client.on('$all', (d) => seen.push(d))
    FakeWebSocket.instances[0].simulateMessage(
      JSON.stringify({ type: 'im_create', data: { body: 'hi' }, sender: 'u-1', room: 'conv-9' }),
    )
    expect(seen).toEqual([{ event: 'im_create', data: { body: 'hi', sender: 'u-1', room: 'conv-9' } }])
  })

  it('non-JSON payloads fall back to the raw channel', async () => {
    await openClient()
    const seen: unknown[] = []
    client.on('raw', (d) => seen.push(d))
    FakeWebSocket.instances[0].simulateMessage('not-json')
    expect(seen).toEqual(['not-json'])
  })

  it('off() unsubscribes a handler', async () => {
    await openClient()
    const seen: unknown[] = []
    const handler = (d: unknown) => seen.push(d)
    client.on('presence', handler)
    client.off('presence', handler)
    FakeWebSocket.instances[0].simulateMessage(JSON.stringify({ type: 'presence', data: { online: [] } }))
    expect(seen).toEqual([])
  })
})

describe('upstream frames', () => {
  it('send() emits the backend-compatible {channel,data,type:"message"} frame', async () => {
    const ws = await openClient()
    client.send('im_msg', { text: 'x' })
    expect(ws.sent).toHaveLength(1)
    expect(JSON.parse(ws.sent[0])).toEqual({
      channel: 'im_msg',
      data: { text: 'x' },
      type: 'message',
    })
  })

  it('joinRoom / leaveRoom emit room control frames', async () => {
    const ws = await openClient()
    client.joinRoom('conv-1')
    client.leaveRoom('conv-1')
    expect(JSON.parse(ws.sent[0])).toEqual({ channel: 'join_room', data: { room_id: 'conv-1' }, type: 'message' })
    expect(JSON.parse(ws.sent[1])).toEqual({ channel: 'leave_room', data: { room_id: 'conv-1' }, type: 'message' })
  })

  it('declarePresence emits the P5 presence frame with the sender identity', async () => {
    const ws = await openClient()
    client.declarePresence('u-1')
    expect(JSON.parse(ws.sent[0])).toEqual({ type: 'presence', data: { sender: 'u-1' } })
  })

  it('send() is a no-op while the socket is not OPEN', () => {
    client.connect() // 创建套接字但不模拟 open
    const ws = FakeWebSocket.instances[0]
    expect(ws.readyState).not.toBe(FakeWebSocket.OPEN)
    client.send('im_msg', { a: 1 })
    expect(ws.sent).toEqual([])
  })
})

describe('useWebSocket', () => {
  it('returns the shared client singleton', () => {
    expect(useWebSocket()).toBe(useWebSocket())
  })

  it('addImListener attaches the handler to the shared client (桌面 IMChat 的监听入口)', async () => {
    // addImListener 走 useWebSocket() 单例（非本文件的 client），需对单例单独连接。
    const shared = useWebSocket()
    const p = shared.connect()
    const ws = FakeWebSocket.instances[FakeWebSocket.instances.length - 1]
    ws.simulateOpen()
    await p
    const seen: unknown[] = []
    addImListener('im_create', (d) => seen.push(d))
    ws.simulateMessage(JSON.stringify({ type: 'im_create', data: { body: 'hi' }, sender: 'u-9' }))
    expect(seen).toEqual([{ body: 'hi', sender: 'u-9' }])
    shared.close()
  })
})

describe('socket lifecycle (error / close / heartbeat / reconnect)', () => {
  it('connect() rejects with the socket error when the socket fails before opening', async () => {
    const p = client.connect()
    const ws = FakeWebSocket.instances[0]
    const err = new Error('boom')
    ws.onerror?.(err)
    await expect(p).rejects.toBe(err)
  })

  it('reopens a new socket 3s after an unexpected close', async () => {
    vi.useFakeTimers()
    const p = client.connect()
    const ws = FakeWebSocket.instances[0]
    ws.simulateOpen()
    await p

    ws.readyState = 3
    ws.onclose?.()
    expect(client.connected).toBe(false)

    vi.advanceTimersByTime(3000)
    expect(FakeWebSocket.instances).toHaveLength(2) // 重连开了新 socket
    const ws2 = FakeWebSocket.instances[1]
    ws2.simulateOpen()
    expect(client.connected).toBe(true)
    vi.useRealTimers()
  })

  it('close() cancels a pending reconnect (no new socket after 3s)', async () => {
    vi.useFakeTimers()
    const p = client.connect()
    const ws = FakeWebSocket.instances[0]
    ws.simulateOpen()
    await p

    ws.readyState = 3
    ws.onclose?.()
    client.close() // 用户主动断开：必须取消自动重连

    vi.advanceTimersByTime(3000)
    expect(FakeWebSocket.instances).toHaveLength(1)
    vi.useRealTimers()
  })

  it('close() while connected suppresses the async onclose reconnect (浏览器会异步派发 onclose)', async () => {
    // 此前 close() 只清 reconnectTimer，但 ws.close() 异步触发的 onclose 仍会
    // scheduleReconnect → 主动关闭后每 3s 永远重连（IMChat 卸载/登出后空转）。
    vi.useFakeTimers()
    const ws = await openClient()

    client.close() // 主动关闭（真实浏览器随后异步触发 onclose）
    ws.readyState = 3
    ws.onclose?.() // 模拟异步 onclose 派发

    vi.advanceTimersByTime(9000)
    expect(FakeWebSocket.instances).toHaveLength(1) // 不重连
    vi.useRealTimers()
  })

  it('close() 后重新连接，再次意外断开仍能重连（残留 reconnectTimer 导致永久不重连）', async () => {
    // 缺陷机制：意外断开排上重连定时器 T1 → 用户 close() 只 clearTimeout(T1) 但引用仍在 →
    // 重连成功后再次意外断开，scheduleReconnect 的 `if (reconnectTimer) return` 因旧引用 truthy 早退 →
    // 永不重连，IM 消息永久收不到。用户可感知（重新登录后收不到消息）。
    vi.useFakeTimers()
    try {
      const p1 = client.connect()
      const ws1 = FakeWebSocket.instances[0]
      ws1.simulateOpen()
      await p1

      // 第一次意外断开 → 排上重连定时器（尚未触发）
      ws1.readyState = 3
      ws1.onclose?.()

      // 用户主动断开：取消那个待重连定时器
      client.close()

      // 重新连接成功（例如用户重新登录 / 重新进入聊天页）
      const p2 = client.connect()
      const ws2 = FakeWebSocket.instances[1]
      ws2.simulateOpen()
      await p2

      // 第二次意外断开 → 应当再次排上重连
      ws2.readyState = 3
      ws2.onclose?.()

      await vi.advanceTimersByTimeAsync(3_000)
      // 期望开启第 3 个 socket；缺陷下 reconnectTimer 仍指向已清除的旧定时器而早退
      expect(FakeWebSocket.instances).toHaveLength(3)
    } finally {
      vi.useRealTimers()
    }
  })
  it('sends a ping heartbeat every 30s while the socket stays open', async () => {
    vi.useFakeTimers()
    const p = client.connect()
    const ws = FakeWebSocket.instances[0]
    ws.simulateOpen()
    await p

    vi.advanceTimersByTime(30_000)
    expect(ws.sent[ws.sent.length - 1]).toBe(JSON.stringify({ type: 'ping' }))
    vi.useRealTimers()
  })

  it('keeps retrying when a reconnection attempt fails (error → reschedule loop)', async () => {
    vi.useFakeTimers()
    const p = client.connect()
    const ws = FakeWebSocket.instances[0]
    ws.simulateOpen()
    await p

    ws.readyState = 3
    ws.onclose?.() // 意外断开 → 3s 后重连

    await vi.advanceTimersByTimeAsync(3000) // 第一次重连开 ws2（退避第 1 档 = 3s）
    const ws2 = FakeWebSocket.instances[1]
    // ws2 的 connect() 是 Promise，onerror 触发 reject → .catch 是微任务，
    // 必须用 async 版 advance 冲掉微任务，第二次重连定时器才会被排上。
    ws2.onerror?.(new Error('still down'))
    // R135：连续失败后第 2 档退避是 6s，不再是固定 3s。
    await vi.advanceTimersByTimeAsync(3000)
    expect(FakeWebSocket.instances).toHaveLength(2)
    await vi.advanceTimersByTimeAsync(3000)

    expect(FakeWebSocket.instances).toHaveLength(3)
    vi.useRealTimers()
  })

  it('a duplicate close event does not schedule a second reconnect (timer guard)', async () => {
    vi.useFakeTimers()
    const p = client.connect()
    const ws = FakeWebSocket.instances[0]
    ws.simulateOpen()
    await p

    ws.readyState = 3
    ws.onclose?.()
    ws.onclose?.() // 同一 socket 重复 close 事件：必须不产生双重重连

    vi.advanceTimersByTime(3000)
    expect(FakeWebSocket.instances).toHaveLength(2)
    vi.useRealTimers()
  })
})

describe('reconnect backoff / jitter (R135)', () => {
  /** 逐个驱动「重连 → 失败」循环，断言每一档的等待时间精确到毫秒。 */
  async function driveFailedReconnects(delays: number[]): Promise<void> {
    const ws = await openClient()
    ws.readyState = 3
    ws.onclose?.()
    for (let i = 0; i < delays.length; i++) {
      const before = FakeWebSocket.instances.length
      await vi.advanceTimersByTimeAsync(delays[i] - 1)
      expect(FakeWebSocket.instances.length).toBe(before)
      await vi.advanceTimersByTimeAsync(1)
      expect(FakeWebSocket.instances.length).toBe(before + 1)
      if (i < delays.length - 1) {
        FakeWebSocket.instances[FakeWebSocket.instances.length - 1].onerror?.(new Error('still down'))
        await vi.advanceTimersByTimeAsync(0)
      }
    }
  }

  it('指数退避并在 30s 封顶：3s → 6s → 12s → 24s → 30s → 30s', async () => {
    vi.useFakeTimers()
    vi.spyOn(Math, 'random').mockReturnValue(1) // 抖动取上界，序列可确定
    await driveFailedReconnects([3_000, 6_000, 12_000, 24_000, 30_000, 30_000])
    vi.useRealTimers()
  })

  it('抖动下限：random=0 时首次等待 1.5s，不会立刻重连', async () => {
    vi.useFakeTimers()
    vi.spyOn(Math, 'random').mockReturnValue(0)
    const ws = await openClient()
    ws.readyState = 3
    ws.onclose?.()
    await vi.advanceTimersByTimeAsync(1_499)
    expect(FakeWebSocket.instances).toHaveLength(1)
    await vi.advanceTimersByTimeAsync(1)
    expect(FakeWebSocket.instances).toHaveLength(2)
    vi.useRealTimers()
  })

  it('断网 30s 内重连次数有界：最多 5 个 socket（旧实现是 11 个）', async () => {
    vi.useFakeTimers()
    vi.spyOn(Math, 'random').mockReturnValue(0) // 最激进抖动：1.5 / 3 / 6 / 12 / 24 ...
    const ws = await openClient()
    ws.readyState = 3
    ws.onclose?.()
    // 1.5 + 3 + 6 + 12 = 22.5s 内成功排上 4 次重连；下一次在 46.5s
    for (const delay of [1_500, 3_000, 6_000, 12_000]) {
      await vi.advanceTimersByTimeAsync(delay)
      FakeWebSocket.instances[FakeWebSocket.instances.length - 1].onerror?.(new Error('still down'))
      await vi.advanceTimersByTimeAsync(0)
    }
    const at22500 = FakeWebSocket.instances.length
    expect(at22500).toBe(5) // 原始 1 + 4 次重连
    await vi.advanceTimersByTimeAsync(30_000 - 22_500)
    expect(FakeWebSocket.instances).toHaveLength(at22500) // 30s 内不再新增
    vi.useRealTimers()
  })

  it('成功打开后重连计数清零：下次断线仍从 3s 起步', async () => {
    vi.useFakeTimers()
    vi.spyOn(Math, 'random').mockReturnValue(1)
    const ws = await openClient()
    ws.readyState = 3
    ws.onclose?.()
    await vi.advanceTimersByTimeAsync(3_000)
    const ws2 = FakeWebSocket.instances[1]
    ws2.simulateOpen() // 重连成功 → 计数清零
    ws2.readyState = 3
    ws2.onclose?.()
    await vi.advanceTimersByTimeAsync(2_999)
    expect(FakeWebSocket.instances).toHaveLength(2)
    await vi.advanceTimersByTimeAsync(1)
    expect(FakeWebSocket.instances).toHaveLength(3)
    vi.useRealTimers()
  })
})

describe('setWebSocketBase', () => {
  afterEach(() => setWebSocketBase(''))

  it('去掉所有尾斜杠后拼出子路径 WebSocket URL', async () => {
    setWebSocketBase('/oa4rust-ws///')
    const p = client.connect()
    const ws = FakeWebSocket.instances[0]
    expect(ws.url).toBe('wss://oa.example/oa4rust-ws/ws/realtime')
    ws.simulateOpen()
    await p
  })
})
