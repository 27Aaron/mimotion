import { currentLocale, navigate, stripLocale } from '@/platform/navigation'

export function requestErrorMessage(error: unknown, fallback = '请求失败') {
  return error instanceof Error && error.message ? error.message : fallback
}

export function jsonMutation<T = unknown>(
  input: RequestInfo | URL,
  method: 'POST' | 'PUT' | 'DELETE',
  body?: unknown,
): Promise<T> {
  return jsonRequest<T>(input, {
    method,
    ...(body !== undefined
      ? {
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(body),
        }
      : {}),
  })
}

export async function jsonRequest<T>(
  input: RequestInfo | URL,
  init?: RequestInit,
): Promise<T> {
  const response = await fetch(input, init)
  if (!response.ok) {
    const data: unknown = await response.json().catch(() => null)
    if (response.status === 401 && stripLocale(window.location.pathname) !== '/login') {
      navigate('/login', currentLocale(), true)
    }
    const message =
      data && typeof data === 'object' && 'error' in data && typeof (data as { error?: unknown }).error === 'string'
        ? (data as { error: string }).error
        : '请求失败'
    throw new Error(message || '请求失败')
  }
  if (response.status === 204) {
    return undefined as T
  }
  const text = await response.text()
  if (!text) {
    return undefined as T
  }
  try {
    return JSON.parse(text) as T
  } catch {
    throw new Error('响应格式无效')
  }
}
