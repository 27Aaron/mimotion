import { jsonMutation, jsonRequest } from '@/lib/api'

export interface XiaomiAccount {
  id: string
  nickname: string
  account: string | null
  status: 'active' | 'error'
  lastSyncAt: string | null
  lastError: string | null
  createdAt: string
  updatedAt: string
  scheduleCount: number
  activeScheduleCount: number
  lastStep: number | null
}

interface XiaomiAccountInput {
  account: string
  password: string
  nickname?: string
}

export function listXiaomiAccounts(): Promise<XiaomiAccount[]> {
  return jsonRequest('/api/xiaomi')
}

export function createXiaomiAccount(input: XiaomiAccountInput) {
  return jsonMutation('/api/xiaomi', 'POST', input)
}

export function updateXiaomiAccount(id: string, input: Partial<XiaomiAccountInput>) {
  return jsonMutation(`/api/xiaomi?id=${id}`, 'PUT', input)
}

export function deleteXiaomiAccount(id: string) {
  return jsonMutation(`/api/xiaomi?id=${id}`, 'DELETE')
}
