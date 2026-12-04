'use strict';
const test = require('node:test'), assert = require('node:assert/strict');
const { operation, answer } = require('../src/assist/private-peer.cjs');
const session = 'session_fixture_0001', attempt = 'A'.repeat(43), fingerprint = 'sha-256 ' + Array(32).fill('AB').join(':');
test('trusted peer operations have closed per-action shapes and bounded packet ingress', () => {
  const values = [{ action: 'prepare', session, grantId: 'grant_fixture_0001' },
    { action: 'seal', session, attempt, ownFingerprint: fingerprint },
    { action: 'observed', session, attempt, fingerprint }, { action: 'check', session, attempt },
    { action: 'packet', session, attempt, text: 'original bytes', ingressNs: '123456789' },
    { action: 'close', session, attempt }, { action: 'inspect', session, grant: '{}' }, { action: 'grant-state', session, grantId: 'grant_fixture_01' }];
  for (const value of values) {
    assert.equal(operation(value), true);
    assert.equal(operation({ ...value, extra: true }), false);
    assert.equal(operation({ ...value, session: '../other' }), false);
    if (value.attempt) assert.equal(operation({ ...value, attempt: 'short' }), false);
  }
  for (const stamp of ['', '-1', '01', '1e9', '18446744073709551616', 123])
    assert.equal(operation({ ...values[4], ingressNs: stamp }), false);
  assert.equal(operation({ ...values[4], text: 'x'.repeat(16385) }), false);
  assert.equal(operation({ ...values[1], ownFingerprint: 'sha-256 aa' }), false);
  assert.equal(operation({ action: 'execute', session, command: 'arbitrary' }), false);
  const replacement = { action: 'resource-replace', session, attempt, grantId: 'grant_fixture_0001' };
  assert.equal(operation(replacement), true);
  assert.equal(operation({ ...replacement, grantId: '../wrong' }), false);
  assert.equal(operation({ ...replacement, attempt: 'short' }), false);
});
test('peer result vocabulary is correlated to the exact private operation', () => {
  const prepare = { outcome: 'ok', result: { attempt, helperTransport: fingerprint, profile: 'legacy', resources: false, resourceChannels: [], generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01' } };
  const seal = { outcome: 'ok', result: { transportSignature: 'B'.repeat(86) } };
  assert.equal(answer({ outcome: 'ok', result: { disposition: 'current', generation: 'G'.repeat(43) } }, 'inspect'), true);
  assert.equal(answer({ outcome: 'ok', result: { generation: 'G'.repeat(43) } }, 'grant-state'), true);
  assert.equal(answer({ outcome: 'ok', result: { ...prepare.result, generation: 'short' } }, 'prepare'), false);
  assert.equal(answer(prepare, 'prepare'), true); assert.equal(answer(prepare, 'seal'), false);
  assert.equal(answer(seal, 'seal'), true); assert.equal(answer(seal, 'observed'), false);
  assert.equal(answer({ outcome: 'ok', result: {} }, 'resource-replace'), true);
  assert.equal(answer(seal, 'resource-replace'), false);
  assert.equal(answer({ outcome: 'ok', result: { ready: true, inputReady: true, inputAllowed: true } }, 'observed'), true);
  assert.equal(answer({ outcome: 'ok', result: {} }, 'unknown'), false);
  assert.equal(answer({ outcome: 'error', code: 'grant-invalid' }, 'prepare'), true);
  assert.equal(answer({ outcome: 'error', code: 'raw-stack-trace' }, 'prepare'), false);
  assert.equal(answer({ ...prepare, extra: true }, 'prepare'), false);
  assert.equal(answer({ outcome: 'ok', result: { ...prepare.result, profile: 'cooperative' } }, 'prepare'), false);
  const resource = { ...prepare.result, profile: 'resources', resources: true, resourceChannels: ['clipboard'] };
  assert.equal(answer({ outcome: 'ok', result: resource }, 'prepare'), true);
  for (const patch of [{ resources: false }, { resourceChannels: [] }, { resourceChannels: ['control'] },
    { resourceChannels: ['clipboard', 'clipboard'] }, { resourceChannels: ['clipboard', 'file', 'other'] }])
    assert.equal(answer({ outcome: 'ok', result: { ...resource, ...patch } }, 'prepare'), false);
  assert.equal(answer({ outcome: 'ok', result: { ready: false, inputReady: true, inputAllowed: true } }, 'check'), false);
  assert.equal(answer({ outcome: 'ok', result: { ready: true, inputReady: true, inputAllowed: false } }, 'check'), false);
});
