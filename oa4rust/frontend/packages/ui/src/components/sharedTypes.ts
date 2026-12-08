// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/** 共享组件公开类型：独立于 .vue SFC，便于 TS 消费方 import type。 */
export interface SearchField { key: string; label: string; placeholder?: string; type?: string; options?: Array<{ value: string; label: string }> }
export interface TableColumn { key: string; label: string; width?: string; align?: 'left' | 'center' | 'right'; tone?: string }
export interface FormField { key: string; label: string; type?: string; placeholder?: string; required?: boolean; options?: Array<{ value: string; label: string }> }
