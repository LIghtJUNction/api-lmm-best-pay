import assert from 'node:assert/strict'
import test from 'node:test'

import { expiryMilliseconds, remainingSeconds } from './expiry.js'

const now = Date.UTC(2026, 6, 31, 11, 0, 0)

test('calculates ten minutes from Unix seconds', () => {
  assert.equal(remainingSeconds(now / 1000 + 600, now), 600)
})

test('accepts Unix milliseconds', () => {
  assert.equal(remainingSeconds(now + 600_000, now), 600)
})

test('treats legacy unzoned server timestamps as UTC', () => {
  assert.equal(expiryMilliseconds('2026-07-31T11:10:00'), now + 600_000)
})

test('rejects invalid expiry values', () => {
  assert.equal(remainingSeconds('not-a-date', now), 0)
})
