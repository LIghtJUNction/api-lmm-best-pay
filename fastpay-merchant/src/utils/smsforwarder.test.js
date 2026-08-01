import assert from 'node:assert/strict'
import test from 'node:test'

import { buildSmsForwarderTemplate } from './smsforwarder.js'

test('SmsForwarder template should forward original notification content', () => {
  assert.equal(
    buildSmsForwarderTemplate(42),
    '{"channelId":42,"packageName":"{{PACKAGE_NAME}}","title":"[title]","msg":"[org_content]","receiveTime":"[receive_time]","timestamp":"[timestamp]","signatureAlgorithm":"Ed25519","sign":"[sign]"}'
  )
})
