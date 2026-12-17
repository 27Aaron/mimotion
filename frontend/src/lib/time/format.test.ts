import assert from 'node:assert/strict'
import test from 'node:test'

import { formatShanghaiDateTime } from './format.ts'

// Historical bug: 56266dc (unify timestamps to ms in Shanghai time, 24h, '-' fallback on invalid)
test('property: formatShanghaiDateTime formats UTC+8 24-hour times and returns "-" for invalid inputs', () => {
  for (const invalid of [null, undefined, '', 'not-a-date', new Date(Number.NaN)]) {
    assert.equal(formatShanghaiDateTime(invalid, 'zh-CN'), '-')
    assert.equal(formatShanghaiDateTime(invalid, 'en-US'), '-')
  }

  // Sweep 365 days across UTC 00:00..23:59 (including the 00:00..07:59 UTC/Shanghai date boundary).
  const baseMs = Date.UTC(2026, 0, 1, 0, 0, 0)
  for (let i = 0; i < 365; i++) {
    const ms = baseMs + i * 24 * 60 * 60 * 1000 + (i % 24) * 60 * 60 * 1000 + (i % 60) * 60 * 1000
    const date = new Date(ms)
    const shanghai = new Date(ms + 8 * 60 * 60 * 1000)
    const expectedHour = String(shanghai.getUTCHours()).padStart(2, '0')
    const expectedMinute = String(shanghai.getUTCMinutes()).padStart(2, '0')

    const formattedZh = formatShanghaiDateTime(date.toISOString(), 'zh-CN')
    assert.ok(
      formattedZh.endsWith(`${expectedHour}:${expectedMinute}`),
      `expected ${formattedZh} to end with ${expectedHour}:${expectedMinute}`,
    )
    assert.ok(!formattedZh.includes('AM') && !formattedZh.includes('PM'))
  }
})
