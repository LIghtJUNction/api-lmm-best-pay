const UNZONED_ISO_DATE_TIME = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?$/

export const expiryMilliseconds = (value) => {
  if (typeof value === 'number' && Number.isFinite(value)) {
    return value < 1_000_000_000_000 ? value * 1000 : value
  }

  if (typeof value !== 'string') return Number.NaN

  const normalized = value.trim()
  if (!normalized) return Number.NaN

  if (/^\d+(?:\.\d+)?$/.test(normalized)) {
    const numericValue = Number(normalized)
    return numericValue < 1_000_000_000_000 ? numericValue * 1000 : numericValue
  }

  const timestamp = Date.parse(
    UNZONED_ISO_DATE_TIME.test(normalized) ? `${normalized}Z` : normalized,
  )
  return timestamp
}

export const remainingSeconds = (expiry, now = Date.now()) => {
  const expiryTime = expiryMilliseconds(expiry)
  if (!Number.isFinite(expiryTime)) return 0
  return Math.max(0, Math.floor((expiryTime - now) / 1000))
}
