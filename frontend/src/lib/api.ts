import { currentLocale, navigate, stripLocale } from '@/platform/navigation'

export function requestErrorMessage(error: unknown, fallback = '请求失败') {
  return error instanceof Error && error.message ? error.message : fallback
}

export async function jsonRequest<T>(
  input: RequestInfo | URL,
  init?: RequestInit,
): Promise<T> {
  const response = await fetch(input, init)
  const data = await response.json().catch(() => ({}))
  if (!response.ok) {
    if (response.status === 401 && stripLocale(window.location.pathname) !== '/login') {
      navigate('/login', currentLocale(), true)
    }
    throw new Error((data as { error?: string }).error || '请求失败')
  }
  return data as T
}
