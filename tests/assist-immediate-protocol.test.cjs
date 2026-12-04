'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { PROTOCOL, FEATURE, negotiate, parse, simulate } = require('../src/assist/immediate-protocol-model.cjs');
const binding = { session: 'session_fixture_01', peer: 'peer_fixture_01', grant: 'grant_fixture_01', gen: 7 };
const message = (kind, epoch, seq, extra) => JSON.stringify({ p: PROTOCOL, v: 1, kind, ...binding, epoch, seq, ...extra });
const status = (state, epoch, seq) => message('status', epoch, seq, { state });
const input = (epoch, seq) => message('input', epoch, seq, { packet: JSON.stringify({
  p: 'palisade.assist.control', v: 2, session: binding.session, grant: binding.grant, gen: binding.gen,
  seq, kind: 'input-button', button: 'left', down: true, sourceGen: 1, t: 100,
}) });

test('successor requires explicit v4 selection and independently qualified native support', () => {
  assert.equal(negotiate([4, 3, 2, 1], 3, ['localYield'], false), false);
  assert.equal(negotiate([4], 4, [], true), false);
  assert.equal(negotiate([4], 4, [FEATURE], true), true);
  for (const args of [[[4], 4, [FEATURE], false], [[3], 4, [FEATURE], true],
    [[3, 4], 3, [FEATURE], true], [[4, 4], 4, [FEATURE], true], [[5], 5, [FEATURE], true]])
    assert.throws(() => negotiate(...args), /unsupported/);
});

test('successor rejects unknown fields, malformed versions, duplicate fields and mismatched inner grant', () => {
  const valid = status('ready', 0, 0);
  assert.equal(parse(valid).state, 'ready');
  assert.throws(() => parse(valid.replace('"ready"', '"active"')), /invalid-message/);
  assert.throws(() => parse(valid.replace('"v":1', '"v":1,"v":1')), /invalid-message/);
  assert.throws(() => parse(valid.replace('"v":1', '"v":2')), /invalid-message/);
  assert.throws(() => parse(status('ready', 0, 0).replace(/}$/, ',"qualified":true}')), /invalid-message/);
  const bad = JSON.parse(input(0, 1));
  bad.packet = bad.packet.replace('grant_fixture_01', 'grant_fixture_02');
  assert.throws(() => parse(JSON.stringify(bad)), /binding-mismatch/);
});

test('only native readiness followed by fresh barrier and native acceptance allows new input', () => {
  const apply = simulate(binding);
  assert.throws(() => apply(status('ready', 0, 0), 'helper'), /binding-mismatch/);
  assert.equal(apply(status('ready', 0, 0), 'native'), 'ready');
  assert.throws(() => apply(status('barrier-accepted', 0, 1), 'native'), /stale-epoch/);
  assert.throws(() => apply(input(0, 0), 'helper'), /yielded/);
  assert.equal(apply(message('barrier', 0, 1), 'helper'), 'barrier-received');
  assert.throws(() => apply(message('barrier', 0, 1), 'helper'), /replay/);
  assert.equal(apply(status('barrier-accepted', 0, 1), 'native'), 'barrier-accepted');
  assert.equal(apply(input(0, 2), 'helper'), 'simulated-admission');
  assert.equal(apply(status('yielded', 1, 2), 'native'), 'yielded');
  assert.throws(() => apply(input(0, 3), 'helper'), /stale-epoch/);
  assert.equal(apply(status('ready', 1, 3), 'native'), 'ready');
  assert.equal(apply(message('barrier', 1, 4), 'helper'), 'barrier-received');
  assert.equal(apply(status('stopped', 1, 4), 'native'), 'stopped');
  assert.throws(() => apply(status('barrier-accepted', 1, 5), 'native'), /revoked/);
  assert.throws(() => apply(input(1, 5), 'helper'), /revoked/);
});
