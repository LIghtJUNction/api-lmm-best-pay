export function buildSmsForwarderTemplate(channelId) {
  return `{"channelId":${channelId},"packageName":"{{PACKAGE_NAME}}","title":"[title]","msg":"[org_content]","receiveTime":"[receive_time]","timestamp":"[timestamp]","signatureAlgorithm":"Ed25519","sign":"[sign]"}`
}
