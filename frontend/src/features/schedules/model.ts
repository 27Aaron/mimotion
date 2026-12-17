export interface Schedule {
  id: string
  xiaomiAccountId: string
  accountNickname: string
  cronExpression: string
  calendarMode: CalendarMode
  minStep: number
  maxStep: number
  isActive: boolean
  lastRunAt: string | null
  nextRunAt: string | null
}

export type CalendarMode = 'weekly' | 'china_workday'

export interface ScheduleFormValue {
  xiaomiAccountId: string
  hour: number
  minute: number
  days: string[]
  calendarMode: CalendarMode
  minStep: number
  maxStep: number
}

export const DEFAULT_SCHEDULE_FORM: ScheduleFormValue = {
  xiaomiAccountId: '',
  hour: 9,
  minute: 0,
  days: ['1', '2', '3', '4', '5'],
  calendarMode: 'weekly',
  minStep: 1000,
  maxStep: 1500,
}

function parseSingleNumber(field: string, fallback: number): number {
  if (field === '*') return fallback
  const single = field.includes('-') ? field.split('-')[0] : field
  if (!/^\d+$/.test(single)) return fallback
  return Number.parseInt(single, 10)
}

function parseWeekdayList(dow: string): number[] | null {
  if (dow === '*') return [1, 2, 3, 4, 5, 6, 0]
  const days = new Set<number>()
  for (const segment of dow.split(',')) {
    if (/^\d+$/.test(segment)) {
      const value = Number.parseInt(segment, 10)
      if (value < 0 || value > 7) return null
      days.add(value % 7)
      continue
    }
    const rangeMatch = /^(\d+)-(\d+)$/.exec(segment)
    if (rangeMatch) {
      const start = Number.parseInt(rangeMatch[1], 10)
      const end = Number.parseInt(rangeMatch[2], 10)
      if (start > end || start < 0 || end > 7) return null
      for (let day = start; day <= end; day++) days.add(day % 7)
      continue
    }
    return null
  }
  return days.size > 0 ? [...days] : null
}

export function parseCron(cron: string): Pick<ScheduleFormValue, 'hour' | 'minute' | 'days'> {
  const parts = cron.trim().split(/\s+/)
  if (parts.length < 5) return { hour: 9, minute: 0, days: ['1', '2', '3', '4', '5'] }
  const [minute, hour, , , dow] = parts
  const parsedDays = parseWeekdayList(dow)
  return {
    hour: parseSingleNumber(hour, 9),
    minute: parseSingleNumber(minute, 0),
    days: parsedDays ? parsedDays.map(String) : ['1', '2', '3', '4', '5'],
  }
}

export function buildCronExpression(form: ScheduleFormValue): string {
  if (form.calendarMode === 'china_workday') {
    return `${form.minute} ${form.hour} * * *`
  }
  const unique = [...new Set(form.days.map((day) => Number.parseInt(day, 10) % 7))]
    .filter((day) => Number.isInteger(day) && day >= 0 && day <= 6)
    .sort((a, b) => a - b)
  const dayOfWeek = unique.length === 7
    ? '*'
    : unique.length === 5 && unique.join(',') === '1,2,3,4,5'
      ? '1-5'
      : unique.join(',')
  return `${form.minute} ${form.hour} * * ${dayOfWeek || '*'}`
}

export function cronSortKey(cron: string): number {
  const parts = cron.trim().split(/\s+/)
  if (parts.length < 5) return 0
  const minute = parseSingleNumber(parts[0], 0)
  const hour = parseSingleNumber(parts[1], 0)
  return hour * 60 + minute
}

export function cronToHuman(
  cron: string,
  translate: (key: string, params?: Record<string, string | number>) => string,
): string {
  const parts = cron.trim().split(/\s+/)
  if (parts.length < 5) return cron
  const [minute, hour, , , dow] = parts
  const parsedHour = hour === '*' ? null : parseSingleNumber(hour, -1)
  const parsedMinute = minute === '*' ? 0 : parseSingleNumber(minute, -1)
  if ((parsedHour !== null && parsedHour < 0) || parsedMinute < 0) return cron
  const hh = parsedHour !== null ? String(parsedHour).padStart(2, '0') : null
  const mm = String(parsedMinute).padStart(2, '0')
  const time = hh ? `${hh}:${mm}` : translate('cronEveryHour')
  const dayKeys = ['daySun', 'dayMon', 'dayTue', 'dayWed', 'dayThu', 'dayFri', 'daySat']

  const formatDayOfWeek = (value: string): string | null => {
    if (value === '*') return translate('cronEveryDay')
    if (value === '1-5') return translate('cronWeekday')
    if (value === '1-6') return translate('cronMonToSat')
    if (value === '0-6' || value === '0,1,2,3,4,5,6') return translate('cronEveryDay')

    const parsed = parseWeekdayList(value)
    if (!parsed) return null
    if (parsed.length === 7) return translate('cronEveryDay')
    if (parsed.length === 1) {
      return `${translate('cronDayPrefix')}${translate(dayKeys[parsed[0]])}`
    }

    const sorted = [...parsed].sort((a, b) => a - b)
    const consecutive = sorted.length >= 3 && sorted.every(
      (day, index) => index === 0 || day === sorted[index - 1] + 1,
    )
    if (consecutive) {
      return translate('cronDayRange', {
        start: translate(dayKeys[sorted[0]]),
        end: translate(dayKeys[sorted[sorted.length - 1]]),
      })
    }

    return `${translate('cronDayPrefix')}${sorted
      .map((day) => translate(dayKeys[day]))
      .join(', ')}`
  }

  const dayOfWeek = formatDayOfWeek(dow)
  if (!dayOfWeek) return cron
  if (!hh) return `${dayOfWeek}, ${translate('cronEveryHourExec')}`
  return `${dayOfWeek} ${time}`
}
