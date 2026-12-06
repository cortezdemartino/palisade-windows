'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { createFileLane } = require('../src/assist/file-lane.cjs');

const a = 'transfer_file_0001';
const b = 'transfer_file_0002';
const turn = () => new Promise(resolve => setImmediate(resolve));
const control = (kind, transfer, fields = {}) => JSON.stringify({ kind, transfer, ...fields });

function fixture(handler) {
  const calls = [], wire = [], events = [];
  const peer = new AbortController();
  const lane = createFileLane({ session: 'session_fixture_001', signal: peer.signal,
    report() {}, emit: event => events.push(event),
    native: async (op, body, signal) => {
      assert.equal(signal.aborted, false);
      calls.push({ op, body, signal });
      return handler(op, body, signal);
    },
    send: async (body, signal) => {
      assert.equal(signal.aborted, false);
      await lane.verify(body, signal);
      wire.push(typeof body === 'string' ? JSON.parse(body) : Buffer.from(body));
    }
  });
  return { lane, peer, calls, wire, events, emit: event => events.push(event) };
}

test('file queue advances only after rejection or verified receipt, with native verification on every frame', async () => {
  let next = 0;
  const f = fixture((op, data) => {
    if (op === 'file-queue') return { transfers: [a, b] };
    if (op === 'file-dequeue') return { transfer: data, packet: control('file-offer', data, { size: 2 }) };
    if (op === 'file-peer') {
      const packet = JSON.parse(data);
      if (packet.kind === 'file-reject') return { packet: null, state: 'rejected' };
      if (packet.kind === 'file-accept') return { packet: null, state: 'sending' };
      if (packet.kind === 'file-receipt') return { packet: null, state: 'verified' };
    }
    if (op === 'file-next') return next++ === 0
      ? { frame: Buffer.from([0, 0, 0, 0, 1, 2]).toString('base64') }
      : { packet: control('file-complete', b) };
    if (op.startsWith('file-verify')) return {};
    assert.fail(op);
  });
  assert.deepEqual(await f.lane.offer('grant_001', f.peer.signal, f.emit, 'multiple'), { transfers: [a, b] });
  await turn();
  assert.deepEqual(f.wire.map(packet => packet.transfer), [a]);
  await f.lane.receive(control('file-reject', a));
  await turn();
  assert.deepEqual(f.wire.map(packet => packet.transfer), [a, b]);
  await f.lane.receive(control('file-accept', a));
  assert.equal(next, 0);
  await f.lane.receive(control('file-accept', b));
  await turn();
  assert.deepEqual(f.wire[2], Buffer.from([0, 0, 0, 0, 1, 2]));
  assert.equal(f.wire[3].kind, 'file-complete');
  assert.equal(f.events.at(-1).state, 'verifying');
  await f.lane.receive(control('file-receipt', b));
  assert.equal(f.events.at(-1).state, 'complete');
  assert.equal(f.lane.owns(b), false);
  assert.equal(f.calls.filter(call => call.op === 'file-verify-frame').length, 1);
});

test('received file fragments are bounded and verification is distinct from native Save', async () => {
  let save;
  const pending = new Promise(resolve => { save = resolve; });
  const f = fixture((op, data) => {
    if (op === 'file-peer') {
      const packet = JSON.parse(data);
      return packet.kind === 'file-offer' ? { packet: control('file-accept', a), state: 'receiving' }
        : { packet: control('file-receipt', a, { result: 'verified' }), state: 'verified' };
    }
    if (op === 'file-save') return pending;
    return {};
  });
  await f.lane.receive(control('file-offer', a, { size: 65536 }));
  const frame = Buffer.alloc(65540, 3);
  frame.writeUInt32BE(0);
  await f.lane.receive(frame);
  const fragments = f.calls.filter(call => call.op === 'file-chunk').map(call => JSON.parse(call.body));
  assert.deepEqual(fragments.map(({ index, offset, last, data }) => [index, offset, last, Buffer.from(data, 'base64').length]),
    [[0, 0, false, 32768], [0, 32768, true, 32768]]);
  assert(frame.every(byte => byte === 0));
  const completion = f.lane.receive(control('file-complete', a));
  await turn();
  assert.deepEqual(f.wire.map(packet => packet.result ?? packet.kind), ['file-accept', 'verified']);
  assert.equal(f.events.at(-1).state, 'awaiting-local-confirmation');
  save({ packet: control('file-receipt', a, { result: 'saved' }), state: 'saved' });
  await completion;
  assert.equal(f.wire.at(-1).result, 'saved');
  assert.equal(f.events.at(-1).state, 'complete');
});

test('cancelling during native Save aborts only that operation and emits no saved receipt', async () => {
  const f = fixture((op, data, signal) => {
    if (op === 'file-peer') return JSON.parse(data).kind === 'file-offer'
      ? { packet: control('file-accept', a), state: 'receiving' }
      : { packet: control('file-receipt', a, { result: 'verified' }), state: 'verified' };
    if (op === 'file-save') return new Promise((_, reject) => signal.addEventListener('abort', () => reject(Error('cancelled')), { once: true }));
    if (op === 'file-cancel') return { packet: control('file-cancel', a) };
    return {};
  });
  await f.lane.receive(control('file-offer', a, { size: 0 }));
  const completion = f.lane.receive(control('file-complete', a));
  await turn();
  await f.lane.cancel(a, f.peer.signal);
  await completion;
  assert.deepEqual(f.wire.map(packet => packet.result ?? packet.kind), ['file-accept', 'verified', 'file-cancel']);
  assert.equal(f.events.at(-1).state, 'cancelled');
  assert.equal(f.peer.signal.aborted, false);
});

test('only the already-retained transfers are announced as resumable and fresh peers explicitly request resume', async () => {
  const f = fixture((op, body) => {
    if (op === 'file-send') return { transfer: a, packet: control('file-offer', a, { size: 1000 }) };
    if (op === 'file-resume') {
      assert.equal(body, a);
      return { transfer: b, packet: control('file-resume-offer', b, { size: 1000, previous: a }) };
    }
    if (op === 'file-peer') return { state: 'rejected', packet: null };
    return {};
  });
  await f.lane.offer('grant_001', f.peer.signal, f.emit);
  const publish = f.lane.prepareInterruption();
  publish([a]);
  assert.equal(f.events.at(-1).resumable, true);
  assert.equal(f.events.at(-1).reason, 'stream-ended');
  assert.equal(f.lane.owns(a), false);
  assert.equal(f.calls.filter(call => call.op === 'file-resume').length, 0);
  assert.deepEqual(await f.lane.resume(a, f.peer.signal, f.emit), { transfer: b });
  assert.equal(f.wire.at(-1).previous, a);
});
