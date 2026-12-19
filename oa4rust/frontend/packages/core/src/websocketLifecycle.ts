// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * WebSocket 的心跳与重连状态机（C10 U6）。
 *
 * 这些状态原本是 `OAWebSocketClient` 的实例字段与三个私有方法；抽出来后行为逐条
 * 保持不变：
 *
 * - 心跳：每 30s 一次，只在 socket 处于 OPEN 时发 ping；
 * - 重连：意外断线 3s 起步指数退避、30s 封顶，再叠 [50%, 100%] 抖动；
 * - 成功打开即清零重连计数；
 * - 主动关闭不排重连（`intentionalClose` 仍由客户端持有并判）。
 *
 * 本模块不是公开导出面的一部分（`index.ts` 不变）。
 */

/** 重连退避起点（R135）：第一次意外断开后 3s 重连。 */
export const RECONNECT_BASE_MS = 3_000

/** 重连退避上限：长断网时不再拉长等待，保证恢复后能及时重连。 */
export const RECONNECT_MAX_MS = 30_000

/** 心跳间隔：30s 一次 ping（只在 OPEN 时发）。 */
export const HEARTBEAT_INTERVAL_MS = 30_000

export class WebSocketLifecycle {
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null
  private heartbeatTimer: ReturnType<typeof setInterval> | null = null
  /** 连续重连次数：成功打开即清零（R135）。 */
  private reconnectAttempts = 0

  /** 开始心跳；`isOpen` 判当前 socket，`ping` 发一次心跳帧。 */
  startHeartbeat(isOpen: () => boolean, ping: () => void): void {
    this.heartbeatTimer = setInterval(() => {
      if (isOpen()) ping()
    }, HEARTBEAT_INTERVAL_MS)
  }

  /** 停掉心跳（幂等）。 */
  stopHeartbeat(): void {
    if (this.heartbeatTimer) {
      clearInterval(this.heartbeatTimer)
      this.heartbeatTimer = null
    }
  }

  /** 成功连接后清零退避计数。 */
  resetAttempts(): void {
    this.reconnectAttempts = 0
  }

  /**
   * 下一次重连等待（R135）：3s 起步指数退避，30s 封顶；
   * 再叠加 [50%, 100%] 抖动，避免服务端重启后大量客户端在同一毫秒重连。
   * 抖动区间取半宽而非 [0, exp]：保证仍有下限进度，不会出现「几乎立刻重连」。
   */
  nextReconnectDelay(): number {
    const backoff = Math.min(
      RECONNECT_BASE_MS * 2 ** this.reconnectAttempts,
      RECONNECT_MAX_MS,
    )
    this.reconnectAttempts += 1
    return backoff * (0.5 + Math.random() * 0.5)
  }

  /** 安排一次重连；已有待执行的重连时不重复排。 */
  scheduleReconnect(reconnect: () => void): void {
    if (this.reconnectTimer) return
    this.reconnectTimer = setTimeout(() => {
      this.reconnectTimer = null
      reconnect()
    }, this.nextReconnectDelay())
  }

  /** 取消待执行的重连（主动关闭时）。 */
  cancelReconnect(): void {
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer)
      this.reconnectTimer = null
    }
  }
}
