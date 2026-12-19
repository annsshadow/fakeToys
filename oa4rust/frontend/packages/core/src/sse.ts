// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * SSE 事件解析（C10 U6，从 stream.ts 抽出）。
 *
 * 只做纯文本解析，不碰网络、定时器与 ApiClient 状态：
 *  - {@link parseSseEvent}：一条原始事件块 → {event, data}（没有 data 行返回 null，
 *    与旧实现「不回调」一致）；
 *  - {@link drainSseEvents}：消费缓冲区里所有以空行分隔的完整事件，返回未闭合尾部。
 *
 * 导出面：本模块**不**从 packages/core 的 index 再导出，属内部模块，
 * 包的公开导出面零变化。
 */

/** 解析后的一条 SSE 事件。 */
export interface SseEvent {
  event: string
  data: string
}

/**
 * 解析一条原始 SSE 事件块。
 *
 * 多行 `data:` 按 SSE 规范用 `\n` 拼接；`event:` 缺省为 `message`。
 * 仅含 `event:`/注释而没有 data 行时返回 null（旧实现也不会回调）。
 */
export function parseSseEvent(raw: string): SseEvent | null {
  let event = 'message'
  const dataLines: string[] = []
  for (const line of raw.split(/\r?\n/)) {
    if (line.startsWith('event:')) event = line.slice(6).trim()
    else if (line.startsWith('data:')) dataLines.push(line.slice(5).trimStart())
  }
  return dataLines.length ? { event, data: dataLines.join('\n') } : null
}

/**
 * 解析缓冲区里所有以空行（容忍 `\r\n`）分隔的完整事件，逐个回调。
 *
 * 返回未闭合的尾部缓冲（调用方继续 append 分块）。
 */
export function drainSseEvents(
  buffer: string,
  emit: (event: string, data: string) => void,
): string {
  let buf = buffer
  for (;;) {
    const match = buf.match(/(?:\r?\n){2}/)
    if (!match || match.index === undefined) return buf
    const parsed = parseSseEvent(buf.slice(0, match.index))
    if (parsed) emit(parsed.event, parsed.data)
    buf = buf.slice(match.index + match[0].length)
  }
}
