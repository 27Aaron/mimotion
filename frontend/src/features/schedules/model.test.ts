import assert from 'node:assert/strict'
import test from 'node:test'

import {
  buildCronExpression,
  cronSortKey,
  cronToHuman,
  parseCron,
  type ScheduleFormValue,
} from './model.ts'

const zhMessages: Record<string, string> = {
  cronEveryHour: '每小时',
  cronEveryHourExec: '每小时执行',
  cronEveryDay: '每天',
  cronWeekday: '工作日',
  cronMonToSat: '周一至周六',
  cronDayPrefix: '周',
  cronDayRange: '周{start}至周{end}',
  daySun: '日',
  dayMon: '一',
  dayTue: '二',
  dayWed: '三',
  dayThu: '四',
  dayFri: '五',
  daySat: '六',
}

const enMessages: Record<string, string> = {
  cronEveryHour: 'Every hour',
  cronEveryHourExec: 'every hour',
  cronEveryDay: 'Every day',
  cronWeekday: 'Weekdays',
  cronMonToSat: 'Mon to Sat',
  cronDayPrefix: '',
  cronDayRange: '{start} to {end}',
  daySun: 'Sun',
  dayMon: 'Mon',
  dayTue: 'Tue',
  dayWed: 'Wed',
  dayThu: 'Thu',
  dayFri: 'Fri',
  daySat: 'Sat',
}

function makeTranslator(messages: Record<string, string>) {
  return (key: string, params?: Record<string, string | number>) => {
    const template = messages[key]
    assert.ok(template !== undefined, `missing translation key: ${key}`)
    if (!params) return template
    return Object.entries(params).reduce(
      (text, [k, v]) => text.replaceAll(`{${k}}`, String(v)),
      template,
    )
  }
}

function makeRng(seed: number) {
  let state = seed >>> 0
  return () => {
    state ^= state << 13
    state ^= state >>> 17
    state ^= state << 5
    return (state >>> 0) / 0x100000000
  }
}

test('property: buildCronExpression -> parseCron round-trips for all non-empty weekday subsets', () => {
  const rng = makeRng(0x5eeda11)
  for (let mask = 1; mask < 128; mask++) {
    const days: string[] = []
    for (let d = 0; d < 7; d++) {
      if ((mask & (1 << d)) !== 0) days.push(String(d))
    }
    const hour = Math.floor(rng() * 24)
    const minute = Math.floor(rng() * 60)
    const form: ScheduleFormValue = {
      xiaomiAccountId: 'acc',
      hour,
      minute,
      days,
      calendarMode: 'weekly',
      minStep: 1000,
      maxStep: 2000,
    }

    const cron = buildCronExpression(form)
    const parsed = parseCron(cron)
    assert.equal(parsed.hour, hour)
    assert.equal(parsed.minute, minute)
    assert.deepEqual(
      [...parsed.days].sort(),
      [...days].sort(),
      `round-trip mismatch for cron=${cron}`,
    )
  }
})

// Historical bugs: #96 (duplicate start day "周一 周一至周三", crash on */2 or 1-5,*, Sunday 7, 0-0 NaN)
test('property: cronToHuman never throws, never duplicates day labels, and cronSortKey is always finite', () => {
  const rng = makeRng(0xcafe1234)
  const zh = makeTranslator(zhMessages)
  const en = makeTranslator(enMessages)

  const dowPool = [
    '*', '0', '1', '2', '3', '4', '5', '6', '7',
    '1-5', '1-6', '0-6', '1,2,3', '2,3,4,5', '5-7', '1-3,5',
    '*/2', '1,*/2', '1-5,*', '01', 'invalid',
  ]
  const minPool = ['0', '5', '30', '59', '0-0', '*', '*/15', 'bad']
  const hourPool = ['0', '9', '18', '23', '9-9', '*', '*/2', 'bad']

  for (let i = 0; i < 500; i++) {
    const m = minPool[Math.floor(rng() * minPool.length)]
    const h = hourPool[Math.floor(rng() * hourPool.length)]
    const dow = dowPool[Math.floor(rng() * dowPool.length)]
    const cron = `${m} ${h} * * ${dow}`

    const sortKey = cronSortKey(cron)
    assert.ok(Number.isFinite(sortKey) && sortKey >= 0, `invalid sortKey=${sortKey} for ${cron}`)

    const parsed = parseCron(cron)
    assert.ok(Number.isFinite(parsed.hour) && Number.isFinite(parsed.minute))

    for (const [locale, t] of [['zh', zh], ['en', en]] as const) {
      const label = cronToHuman(cron, t)
      assert.equal(typeof label, 'string')
      assert.ok(label.length > 0)
      assert.ok(!label.includes('undefined'), `undefined leaked in ${locale} for ${cron}: ${label}`)
      assert.ok(!label.includes('NaN'), `NaN leaked in ${locale} for ${cron}: ${label}`)
      assert.ok(!/周[一二三四五六日]\s+周[一二三四五六日]至/.test(label), `duplicate zh day in ${label}`)
      assert.ok(!/(Mon|Tue|Wed|Thu|Fri|Sat|Sun) \1 to /.test(label), `duplicate en day in ${label}`)
    }
  }

  assert.equal(cronToHuman('0 9 * * 1,2,3', zh), '周一至周三 09:00')
  assert.equal(cronToHuman('0 9 * * 1,2,3', en), 'Mon to Wed 09:00')
  assert.equal(cronToHuman('0 9 * * 7', zh), '周日 09:00')
  assert.equal(cronToHuman('0 9 * * */2', zh), '0 9 * * */2')
})
