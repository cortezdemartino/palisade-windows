'use strict';
// Orchestration only. No native endpoint, consent, input or media acceptance.
const test = require('node:test'), assert = require('node:assert/strict');
const fs = require('node:fs'), vm = require('node:vm');
const { NativeBridgeError } = require('../src/assist/native-protocol.cjs');
const turn = () => new Promise(resolve => setImmediate(resolve));
function deferred() { let resolve; const promise = new Promise(done => { resolve = done; }); return { promise, resolve }; }
function setup({ enabled = true, clipboardImageReceive = false, clipboardSync = false } = {}) {
  const requests = [], selections = [], order = [], peerRequests = [], bootstraps = [];
  let bootstrap = async () => { throw new NativeBridgeError("binding-mismatch"); };
  let captureHealth = true;
  let ice = async () => ({ iceServers: [], iceTransportPolicy: 'all' });
  const textCalls=[], outbound=[], statuses=[];
  let text = async () => { throw new NativeBridgeError('grant-invalid'); };
  let peerOptions, peerClosed = 0, nativePeer = async operation => operation.action === 'prepare'
    ? { attempt: 'A'.repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'), profile: 'legacy', resources: false, resourceChannels: [], generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01' }
    : operation.action === 'seal' ? { transportSignature: 'B'.repeat(86) } : ['observed', 'check'].includes(operation.action) ? { ready: true, inputReady: true, inputAllowed: true } : {};
  let options, closed = 0, disposed = 0, fence = null, onStart = async () => ({ operation: 'capture_fixture_01' });
  const lost = new AbortController();
  const channel = {
    extension: async request => { order.push(request.state); return {}; },
    resourceText: async (...args) => { textCalls.push(args); return text(...args); },
    peerIce: (...args) => ice(...args),
    resourceSession: async (...args) => { bootstraps.push(args); return bootstrap(...args); },
    peer: async (operation, document) => { peerRequests.push({ operation, document }); return nativePeer(operation); },
    configureCapture: async value => { order.push(['configure', value]); return enabled; },
    request: async (request, document) => {
      requests.push({ request, document }); order.push(request.op);
      if (request.op === 'capture.stop' && fence) await fence.promise;
      return request.op === 'capture.start' ? { operation: request.operation } : {};
    },
    captureHealth: async () => captureHealth,
    selectCapture: async (selection, document) => { selections.push({ selection, document }); },
    inspectLocalIce: async () => ({ candidates: [] }),
    wait: () => new Promise(() => {}), close: async () => { closed++; },
    signal: lost.signal,
  };
  const context = { module: { exports: {} }, AbortController, AbortSignal, setInterval, clearInterval,
    require(name) {
      if (name === './file-lane.cjs') return require('../src/assist/file-lane.cjs');
      if (name === './live-channel.cjs') return { openLiveChannel: async () => channel };
      if (name === './native-protocol.cjs') return { NativeBridgeError };
      if (name === './native-extension.cjs') return require('../src/assist/native-extension.cjs');
      if (name === './remote-input-peer.cjs') return { createOwnedInputPeer: async value => {
        peerOptions = value;
        let closed = false;
        return { offer: async () => ({ sdp: 'owned-answer', fingerprint: 'sha-256 ' + Array(32).fill('CD').join(':') }),
          candidate: async () => { order.push('owned-candidate'); },
          fenceInput() { order.push('fence-owned-input'); },
          sendResource: async (lane, packet, {signal}={}) => {
            if(signal?.aborted) throw new NativeBridgeError('cancelled');
            await value.onResourceSend(lane,packet,value.signal,signal);
            if(signal?.aborted) throw new NativeBridgeError('cancelled');
            outbound.push({lane,packet});
          },
          close: async () => { if (!closed) { closed = true; peerClosed++; await value.onClosed('stopped'); } } };
      } };
      if (name === './capture-publication.cjs') return { createCapturePublication: value => {
        options = value;
        return { dispose() { disposed++; }, dispatch: (...args) => onStart(...args), isCurrent: () => false };
      } };
      return require(name);
    },
  };
  vm.runInNewContext(fs.readFileSync(require.resolve('../src/assist/native-runtime.cjs'), 'utf8'), context);
  const screen = { getAllDisplays: () => [{ id: 9, bounds: { x: -1000, y: 0, width: 1000, height: 800 } }],
    dipToScreenRect: (_window, bounds) => ({ x: bounds.x * 2, y: 0, width: 2000, height: 1600 }) };
  const runtime = context.module.exports.createNativeRuntime({ lifecycle: {}, captureOptions: { screen, clipboardImageReceive, clipboardSync }, onStatus:value=>statuses.push(value) });
  const scope = () => { const abort = new AbortController(); return { abort, signal: abort.signal, generation: 7, emit: () => true }; };
  return { runtime, requests, selections, order, scope, options: () => options, closed: () => closed,
    bootstrap: value => { bootstrap = value; }, bootstraps,
    ice: value => { ice = value; },
    health: value => { captureHealth = value; },
    text: value => { text=value; }, textCalls, outbound, statuses,
    peerOptions: () => peerOptions, peerClosed: () => peerClosed, peerRequests, nativePeer: value => { nativePeer = value; },
    lose: () => lost.abort(), disposed: () => disposed,
    fence: value => { fence = value; }, onStart: value => { onStart = value; } };
}
const peerOffer = { op: 'peer.offer', session: 'session_fixture_0001', grantId: 'grant_fixture_0001', sdp: 'helper-offer' };

async function textRuntime(options) {
  const h=setup(options);await h.runtime.ready;
  h.nativePeer(async op=>op.action==='prepare'?{attempt:'T'.repeat(43),helperTransport:'sha-256 '+Array(32).fill('AB').join(':'),
    profile:'resources',resources:true,resourceChannels:['clipboard'],generation:'G'.repeat(43),sourceOperation:'capture_fixture_01'}:
    op.action==='seal'?{transportSignature:'B'.repeat(86)}:['check','observed'].includes(op.action)?{ready:true,inputReady:false,inputAllowed:false}:{});
  await h.runtime.dispatch(peerOffer,h.scope());await h.peerOptions().onObserved(h.peerOptions().helperTransport);return h;
}
const textRequest={p:'palisade.assist.native.ext',v:3,op:'resource.send-text',session:peerOffer.session,grantId:peerOffer.grantId};

test('outbound image waits for exact accepted transfer and verifies every binary frame', async () => {
  const h = await textRuntime({ clipboardImageReceive: true });
  const transfer = 'image_transfer_01', frame = Buffer.from([0, 0, 0, 0, 1, 2]);
  const offer = JSON.stringify({ kind: 'clipboard-image', size: 2 });
  let next = 0;
  h.text(async (_session, _attempt, op) => {
    if (op.action === 'image-send') return { transfer, packet: offer };
    if (op.action === 'image-peer') return { accepted: JSON.parse(op.text).kind === 'file-accept', receipt: null };
    if (op.action === 'image-next') return next++ === 0 ? { frame: frame.toString('base64'), packet: null } : { packet: 'complete', frame: null };
    if (op.action === 'image-verify-frame') assert.equal(op.text, frame.toString('base64'));
    return {};
  });
  const result = await h.runtime.dispatch({ ...textRequest, op: 'resource.send-image' }, h.scope());
  assert.equal(result.transfer, transfer);
  const peer = h.peerOptions();
  await peer.onResource('clipboard', JSON.stringify({ kind: 'file-accept', transfer: 'foreign_transfer' }));
  // Foreign controls cannot advance the staged sender.
  assert.equal(next, 0);
  await peer.onResource('clipboard', JSON.stringify({ kind: 'file-accept', transfer }));
  assert.equal(next, 2);
  assert.deepEqual(h.outbound.map(x => x.packet), [offer, frame, 'complete']);
  await h.runtime.stopAll();
});

test('sync announces on and off through one-use native sends and reports its direction', async () => {
  const h = await textRuntime({ clipboardSync: true });
  h.text(async (_session, _attempt, op) => {
    if (op.action === 'sync-on') return { capability: 'clipboard_to_guest' };
    if (op.action === 'sync-poll') return { packet: 'native-sync-on' };
    if (op.action === 'sync-off-packet') return { packet: 'native-sync-off' };
    return {};
  });
  const scope = h.scope(), events = [];
  scope.emit = event => { events.push(event); return true; };
  const on = { ...textRequest, op: 'resource.sync', state: 'on' };
  await h.runtime.dispatch(on, scope);
  await turn();
  await h.runtime.dispatch({ ...on, state: 'off' }, scope);
  assert.deepEqual(events.map(e => [e.capability, e.state]), [['clipboard_to_guest', 'on'], ['clipboard_to_guest', 'off']]);
  assert.deepEqual(h.outbound.map(x => x.packet), ['native-sync-on', 'native-sync-off']);
  assert.equal(h.textCalls.filter(call => call[2].action === 'verify-send').length, 2);
  await h.runtime.stopAll();
});

test('sync off reports local completion even when the peer notice cannot be built', async () => {
  const h = await textRuntime({ clipboardSync: true });
  h.text(async (_session, _attempt, op) => {
    if (op.action === 'sync-on') return { capability: 'clipboard_to_guest' };
    if (op.action === 'sync-off-packet') throw new NativeBridgeError('revoked');
    return {};
  });
  const scope = h.scope(), events = [];
  scope.emit = event => { events.push(event); return true; };
  const request = { ...textRequest, op: 'resource.sync', state: 'on' };
  await h.runtime.dispatch(request, scope);
  await h.runtime.dispatch({ ...request, state: 'off' }, scope);
  assert.deepEqual(events.map(event => event.state), ['on', 'off']);
  assert.ok(h.order.includes('off'));
  assert.match(h.statuses.at(-1), /stopped locally/);
  await h.runtime.stopAll();
});

test('clipboard image receive keeps wire framing on the owned channel and splits native IPC fragments', async () => {
  const h = await textRuntime({ clipboardImageReceive: true });
  h.text(async (_session, _attempt, operation) => {
    if (operation.action === 'image-offer') return { packet: '{"kind":"file-accept","transfer":"image_transfer_01"}' };
    if (operation.action === 'image-finish') return { packet: 'native-image-receipt' };
    return {};
  });
  const peer = h.peerOptions();
  const frame = Buffer.alloc(65540);
  frame.fill(0xab, 4);
  await peer.onResource('clipboard', frame);
  assert.equal(h.textCalls.length, 0);
  await peer.onResource('clipboard', '{"kind":"clipboard-image"}');
  await peer.onResource('clipboard', frame);
  await peer.onResource('clipboard', '{"kind":"file-complete"}');
  const operations = h.textCalls.map((call) => call[2]);
  assert.deepEqual(operations.map(op => op.action),
    ['image-offer', 'verify-send', 'image-chunk', 'image-chunk', 'image-finish', 'verify-send']);
  const first = JSON.parse(operations[2].text), second = JSON.parse(operations[3].text);
  assert.equal(first.index, 0); assert.equal(first.offset, 0); assert.equal(first.last, false);
  assert.equal(second.index, 0); assert.equal(second.offset, 32768); assert.equal(second.last, true);
  assert.deepEqual(Buffer.concat([Buffer.from(first.data, 'base64'), Buffer.from(second.data, 'base64')]), frame.subarray(4));
  assert.deepEqual(h.outbound.map(value => value.packet), ['{"kind":"file-accept","transfer":"image_transfer_01"}', 'native-image-receipt']);
  assert(!h.statuses.some(value => value.includes(first.data)));
  await h.runtime.stopAll();
});

test('late resource lane replaces only its exact native-validated peer', async () => {
  for (const first of ['clipboard', 'file']) {
    const second = first === 'clipboard' ? 'file' : 'clipboard';
    const h = setup();
    await h.runtime.ready;
    let prepared = 0, allowed = false;
    h.nativePeer(async op => {
      if (op.action === 'prepare') {
        const successor = ++prepared > 1;
        return { attempt: (successor ? 'B' : 'A').repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'),
          profile: 'resources', resources: true, resourceChannels: successor ? [first, second] : [first],
          generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01' };
      }
      if (op.action === 'resource-replace') {
        assert.equal(op.attempt, 'A'.repeat(43));
        assert.equal(op.grantId, 'other_grant_01');
        if (!allowed) throw new NativeBridgeError('grant-invalid');
      }
      if (op.action === 'seal') return { transportSignature: 'B'.repeat(86) };
      if (['check', 'observed'].includes(op.action)) return { ready: true, inputReady: false, inputAllowed: false };
      return {};
    });
    await h.runtime.dispatch(peerOffer, h.scope());
    const old = h.peerOptions();
    await old.onObserved(old.helperTransport);
    const replacement = { ...peerOffer, grantId: 'other_grant_01' };
    await assert.rejects(h.runtime.dispatch(replacement, h.scope()), { code: 'grant-invalid' });
    assert.equal(h.peerClosed(), 0);
    allowed = true;
    await h.runtime.dispatch(replacement, h.scope());
    assert.deepEqual(Array.from(h.peerOptions().resourceChannels), [first, second]);
    assert.equal(h.peerClosed(), 1);
    const notificationCount = h.statuses.length;
    await old.onClosed();
    assert.equal(h.statuses.length, notificationCount);
    assert.equal(h.peerRequests.filter(item => item.operation.action === 'close' && item.operation.attempt === 'A'.repeat(43)).length, 1);
    assert(!h.peerRequests.some(item => item.operation.action === 'close' && item.operation.attempt === 'B'.repeat(43)));
    await h.runtime.stopAll();
  }
});

test('ICE candidate awaiting the old native attempt cannot reach or cancel the replacement', async () => {
  const h = setup(), checked = deferred(), release = deferred();
  await h.runtime.ready;
  let prepared = 0;
  h.nativePeer(async op => {
    if (op.action === 'prepare') return {
      attempt: (++prepared === 1 ? 'A' : 'B').repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'),
      profile: 'resources', resources: true, resourceChannels: ['clipboard'],
      generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01',
    };
    if (op.action === 'seal') return { transportSignature: 'B'.repeat(86) };
    if (op.action === 'check' && op.attempt === 'A'.repeat(43)) {
      checked.resolve();
      await release.promise;
    }
    return {};
  });
  await h.runtime.dispatch(peerOffer, h.scope());
  const scope = h.scope();
  const candidate = h.runtime.dispatch({ op: 'peer.candidate', session: peerOffer.session,
    candidate: 'candidate:fixture', mid: '0' }, scope);
  void candidate.catch(() => {});
  await checked.promise;
  await h.peerOptions().onClosed();
  await h.runtime.dispatch(peerOffer, h.scope());
  release.resolve();
  await assert.rejects(candidate, { code: 'stopped' });
  scope.abort.abort();
  assert(!h.order.includes('owned-candidate'));
  assert(!h.peerRequests.some(item => item.operation.action === 'close' && item.operation.attempt === 'B'.repeat(43)));
  await h.runtime.stopAll();
});

test('unscoped late resource offer cannot retire a shared peer while input is live', async () => {
  const h = setup();
  await h.runtime.ready;
  h.nativePeer(async op => op.action === 'prepare' ? {
    attempt: 'A'.repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'),
    profile: 'input2', resources: true, resourceChannels: ['clipboard'], generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01',
  } : op.action === 'seal' ? { transportSignature: 'B'.repeat(86) } :
    ['check', 'observed'].includes(op.action) ? { ready: true, inputReady: true, inputAllowed: true } : {});
  await h.runtime.dispatch(peerOffer, h.scope());
  const peer = h.peerOptions();
  await peer.onObserved(peer.helperTransport);
  await assert.rejects(h.runtime.dispatch({ ...peerOffer, grantId: 'different_grant' }, h.scope()), { code: 'stale-operation' });
  assert.equal(h.peerClosed(), 0);
  assert(!h.peerRequests.some(item => item.operation.action === 'resource-replace'));
  await h.runtime.stopAll();
});
test('native text flows forward only through exact peer and public results/status never contain clipboard content',async()=>{
  const h=await textRuntime();const payload='synthetic native-only clipboard packet';
  h.text(async(_session,_attempt,operation)=>operation.action==='send'?{transfer:'transfer_fixture_01',bytes:10,packet:payload}:{});
  const scope=h.scope(),events=[];scope.emit=value=>{events.push(value);return true;};
  const result=await h.runtime.dispatch(textRequest,scope);
  assert.deepEqual(Object.keys(result),['transfer']);assert.equal(result.transfer,'transfer_fixture_01');
  assert.equal(h.outbound.length,1);assert.equal(h.outbound[0].packet,payload);
  assert.equal(h.textCalls[1][2].action,'verify-send');assert.equal(h.textCalls[1][4],scope.signal);
  assert.equal(events[0].state,'complete');assert.equal(JSON.stringify(events).includes(payload),false);
  assert.equal(JSON.stringify(result).includes('packet'),false);
  h.text(async()=>{throw new NativeBridgeError('consent-denied');});
  await h.peerOptions().onResource('clipboard','untrusted text');assert.equal(h.peerClosed(),0);
  h.text(async()=>{throw new NativeBridgeError('cancelled');});
  await h.peerOptions().onResource('clipboard','untrusted text');assert(h.statuses.includes('Clipboard operation could not be confirmed'));
  assert.equal(h.peerClosed(),0);await h.runtime.stopAll();
});
test('canceling a text request while native send verification waits cannot transmit on the retained resource connection',async()=>{
  const h=await textRuntime();const entered=deferred(),release=deferred();
  h.text(async(_s,_a,op)=>{if(op.action==='send')return{transfer:'transfer_fixture_01',bytes:10,packet:'synthetic native-only packet'};
    entered.resolve();await release.promise;return{};});
  const scope=h.scope();const sending=h.runtime.dispatch(textRequest,scope);void sending.catch(()=>{});
  await entered.promise;scope.abort.abort();release.resolve();await assert.rejects(sending,{code:'cancelled'});
  assert.equal(h.outbound.length,0);assert.equal(h.peerClosed(),0);await h.runtime.stopAll();
});

test('peer construction uses only native ICE and a failed or source-stale lookup cannot fall back to direct transport', async () => {
  const h = setup(); await h.runtime.ready;
  const config = { iceServers: [{ urls: ['turns:fixture.example:5349?transport=tcp'],
    username: '1800000600:' + 'p'.repeat(22), credential: Buffer.alloc(20, 1).toString('base64') }], iceTransportPolicy: 'relay' };
  h.ice(async (session, attempt, document, signal) => {
    assert.equal(session, peerOffer.session); assert.equal(attempt, 'A'.repeat(43));
    assert.equal(document, 7); assert.equal(signal.aborted, false); return config;
  });
  await h.runtime.dispatch(peerOffer, h.scope()); assert.equal(h.peerOptions().iceConfiguration, config);
  await h.runtime.stopAll();
  for (const sourceLoss of [false, true]) {
    const failed = setup(); await failed.runtime.ready;
    const pending = deferred(), entered = deferred();
    failed.ice(async () => { entered.resolve(); await pending.promise; if (!sourceLoss) throw new NativeBridgeError('timeout'); return config; });
    const offer = failed.runtime.dispatch(peerOffer, failed.scope()); void offer.catch(() => {});
    await entered.promise;
    if (sourceLoss) await failed.runtime.dispatch({ op: 'capture.stop', operation: 'capture_fixture_01' }, failed.scope());
    pending.resolve(); await assert.rejects(offer, { code: sourceLoss ? 'stopped' : 'timeout' });
    assert.equal(failed.peerOptions(), undefined);
    assert(failed.peerRequests.some(value => value.operation.action === 'close' && value.operation.attempt === 'A'.repeat(43)));
    await failed.runtime.stopAll();
  }
});

test('resource-only connection never reports control active and can reconnect after input Stop', async () => {
  const h = setup(); await h.runtime.ready;
  h.bootstrap(async () => ({}));
  h.nativePeer(async operation => operation.action === 'prepare' ? {
    attempt: 'R'.repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'),
    profile: 'resources', resources: true, resourceChannels: ['clipboard'], generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01'
  } : operation.action === 'seal' ? { transportSignature: 'B'.repeat(86) } :
    ['check', 'observed'].includes(operation.action) ? { ready: true, inputReady: false, inputAllowed: false } : {});
  await h.runtime.dispatch({ op: 'peer.close', session: peerOffer.session }, h.scope());
  const scope = h.scope(), events = []; let retained = 0;
  scope.emit = value => { events.push(value); return true; }; scope.retainResources = () => { retained++; };
  await h.runtime.dispatch(peerOffer, scope);
  assert.equal(h.bootstraps.length, 1); assert.equal(retained, 1);
  const peer = h.peerOptions(); await peer.onObserved(peer.helperTransport);
  await assert.rejects(peer.onPacket('input is forbidden', null, '1'), { code: 'stopped' });
  await peer.onClosed(); assert.equal(events.length, 0);
  assert.equal(h.peerRequests.some(value => value.operation.action === 'packet'), false);
  await h.runtime.stopAll();
});

test('shared resource readiness discards early gestures without permanently fencing a starting input worker', async () => {
  const h = setup(); await h.runtime.ready;
  let ready = false;
  h.nativePeer(async operation => operation.action === 'prepare' ? {
    attempt: 'S'.repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'),
    profile: 'input2', resources: true, resourceChannels: ['file'], generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01'
  } : operation.action === 'seal' ? { transportSignature: 'B'.repeat(86) } :
    ['check', 'observed'].includes(operation.action) ? { ready: true, inputReady: ready, inputAllowed: true } : {});
  const scope = h.scope(), events = []; scope.emit = value => { events.push(value); return true; };
  await h.runtime.dispatch(peerOffer, scope);
  const peer = h.peerOptions(); await peer.onObserved(peer.helperTransport);
  await peer.onPacket('early discarded gesture', null, '1'); await peer.onCheck();
  assert.equal(h.peerRequests.some(value => value.operation.action === 'packet'), false);
  assert.equal(h.order.includes('fence-owned-input'), false); assert.equal(events.length, 0);
  ready = true; await peer.onCheck();
  await peer.onPacket('fresh gesture', null, '2');
  assert.equal(h.peerRequests.at(-1).operation.text, 'fresh gesture');
  assert.equal(events.length, 1); assert.equal(events[0].state, 'active');
  await h.runtime.dispatch({ op: 'peer.close', session: peerOffer.session }, h.scope());
  assert.equal(h.peerClosed(), 0); assert(h.order.includes('fence-owned-input'));
  await assert.rejects(peer.onPacket('stopped gesture', null, '3'), { code: 'stopped' });
  await h.runtime.dispatch({ op: 'peer.candidate', session: peerOffer.session, candidate: '', mid: null }, h.scope());
  assert.equal(h.peerClosed(), 0);
  await h.runtime.stopAll();
});
test('fresh input offers can connect only after a new native grant exchange and old callbacks cannot stop a successor', async () => {
  const h = setup(); await h.runtime.ready;
  let prepared = 0;
  h.nativePeer(async operation => {
    if (operation.action === 'inspect') return { disposition: 'replacement', generation: 'G'.repeat(43) };
    if (operation.action === 'grant-state') return { generation: 'H'.repeat(43) };
    if (operation.action === 'prepare') return { attempt: (++prepared === 1 ? 'A' : 'B').repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'), profile: 'legacy', resources: false, resourceChannels: [], generation: (prepared === 1 ? 'G' : 'H').repeat(43), sourceOperation: 'capture_fixture_01' };
    if (operation.action === 'seal') return { transportSignature: 'C'.repeat(86) };
    return ['check', 'observed'].includes(operation.action) ? { ready: true, inputReady: true, inputAllowed: true } : {};
  });
  await h.runtime.dispatch(peerOffer, h.scope());
  const old = h.peerOptions();
  await old.onObserved(old.helperTransport);
  await h.runtime.dispatch({ op: 'peer.close', session: peerOffer.session }, h.scope());
  await assert.rejects(h.runtime.dispatch(peerOffer, h.scope()), { code: 'stale-operation' });
  await h.runtime.dispatch({ op: 'grant.offer', session: peerOffer.session,
    grant: JSON.stringify({ grant: { grantId: 'fresh_grant_0001', capability: 'control_mouse' } }) }, h.scope());
  await h.runtime.dispatch({ ...peerOffer, grantId: 'fresh_grant_0001' }, h.scope());
  const fresh = h.peerOptions(); await fresh.onObserved(fresh.helperTransport);
  const genericStops = h.requests.filter(value => value.request.op === 'peer.close').length;
  await old.onClosed();
  await assert.rejects(old.onPacket('old gesture', null, '123'), { code: 'stopped' });
  await fresh.onPacket('fresh gesture', null, '456');
  assert.equal(h.peerRequests.at(-1).operation.attempt, 'B'.repeat(43));
  assert.equal(h.peerRequests.at(-1).operation.text, 'fresh gesture');
  assert.equal(h.requests.filter(value => value.request.op === 'peer.close').length, genericStops);
  assert(h.peerRequests.filter(value => value.operation.action === 'close').every(value => value.operation.attempt === 'A'.repeat(43)));
  await h.runtime.stopAll();
});
test('a same-generation permission ACK and a refused replacement leave the working peer intact', async () => {
  const h = setup(); await h.runtime.ready;
  await h.runtime.dispatch(peerOffer, h.scope());
  const active = h.peerOptions();
  h.nativePeer(async operation => {
    if (operation.action === 'inspect') return { disposition: 'additional', generation: 'G'.repeat(43) };
    if (operation.action === 'grant-state') return { generation: 'G'.repeat(43) };
    return ['check', 'observed'].includes(operation.action) ? { ready: true, inputReady: true, inputAllowed: true } : {};
  });
  await h.runtime.dispatch({ op: 'grant.offer', session: peerOffer.session,
    grant: JSON.stringify({ grant: { grantId: 'keyboard_grant_01', capability: 'control_keyboard' } }) }, h.scope());
  assert.equal(h.peerClosed(), 0);
  await active.onPacket('current', null, '123');
  h.nativePeer(async operation => {
    if (operation.action === 'inspect') throw new NativeBridgeError('transport-mismatch');
    return {};
  });
  await assert.rejects(h.runtime.dispatch({ op: 'grant.offer', session: peerOffer.session,
    grant: JSON.stringify({ grant: { grantId: 'untrusted_grant_01', capability: 'control_mouse' } }) }, h.scope()), { code: 'transport-mismatch' });
  assert.equal(h.peerClosed(), 0);
  await active.onPacket('still current', null, '456');
  await h.runtime.stopAll();
});

test('first input on a resource-only peer waits for native grant acknowledgement before retiring its exact transport', async () => {
  const h = await textRuntime();
  const old = h.peerOptions(), entered = deferred(), acknowledged = deferred();
  h.nativePeer(async operation => {
    if (operation.action === 'inspect') return { disposition: 'additional', generation: 'G'.repeat(43) };
    if (operation.action === 'grant-state') { entered.resolve(); await acknowledged.promise; return { generation: 'G'.repeat(43) }; }
    return {};
  });
  const request = h.runtime.dispatch({ op: 'grant.offer', session: peerOffer.session,
    grant: JSON.stringify({ grant: { grantId: 'first_input_grant_01', capability: 'control_mouse' } }) }, h.scope());
  await entered.promise; assert.equal(h.peerClosed(), 0);
  acknowledged.resolve(); await request; assert.equal(h.peerClosed(), 1);
  assert(h.peerRequests.some(({ operation }) => operation.action === 'close' && operation.attempt === 'T'.repeat(43)));
  await assert.rejects(old.onResource('clipboard', 'stale packet'), { code: 'stopped' });
  await h.runtime.stopAll();
});
test('a new Host Stop during fresh ACK verification cannot be cleared by the older request', async () => {
  const h = setup(); await h.runtime.ready;
  await h.runtime.dispatch(peerOffer, h.scope());
  await h.runtime.dispatch({ op: 'peer.close', session: peerOffer.session }, h.scope());
  const entered = deferred(), state = deferred();
  h.nativePeer(async operation => {
    if (operation.action === 'inspect') return { disposition: 'replacement', generation: 'G'.repeat(43) };
    if (operation.action === 'grant-state') { entered.resolve(); await state.promise; return { generation: 'H'.repeat(43) }; }
    return {};
  });
  const fresh = assert.rejects(h.runtime.dispatch({ op: 'grant.offer', session: peerOffer.session,
    grant: JSON.stringify({ grant: { grantId: 'fresh_grant_0001', capability: 'control_mouse' } }) }, h.scope()), { code: 'stopped' });
  await entered.promise;
  await h.runtime.dispatch({ op: 'peer.close', session: peerOffer.session }, h.scope());
  state.resolve(); await fresh;
  await assert.rejects(h.runtime.dispatch(peerOffer, h.scope()), { code: 'stale-operation' });
  assert.equal(h.requests.filter(v => v.request.op === 'peer.close').length, 2);
  await h.runtime.stopAll();
});
test('independent resource grant exchange cannot reopen a stopped input association', async () => {
  const h = setup(); await h.runtime.ready;
  await h.runtime.dispatch(peerOffer, h.scope());
  await h.runtime.dispatch({ op: 'peer.close', session: peerOffer.session }, h.scope());
  await h.runtime.dispatch({ op: 'grant.offer', session: peerOffer.session,
    grant: JSON.stringify({ grant: { grantId: 'resource_grant_01', capability: 'clipboard_to_host' } }) }, h.scope());
  await assert.rejects(h.runtime.dispatch(peerOffer, h.scope()), { code: 'stale-operation' });
  assert.equal(h.peerRequests.filter(value => value.operation.action === 'prepare').length, 1);
  await h.runtime.stopAll();
});
test('source stopped during native preparation cannot construct a late peer', async () => {
  const h = setup(); await h.runtime.ready;
  const prepared = deferred(), entered = deferred();
  h.nativePeer(async () => { entered.resolve(); await prepared.promise;
    return { attempt: 'A'.repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'), profile: 'legacy', resources: false, resourceChannels: [], generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01' };
  });
  const offering = assert.rejects(h.runtime.dispatch(peerOffer, h.scope()), { code: 'stopped' });
  await entered.promise;
  await h.runtime.dispatch({ op: 'capture.stop', operation: 'capture_fixture_01' }, h.scope());
  prepared.resolve(); await offering;
  assert.equal(h.peerOptions(), undefined);
  await h.runtime.stopAll();
});
test('unknown or retired source cancellation cannot close a peer on another source', async () => {
  const h = setup(); await h.runtime.ready;
  await h.runtime.dispatch(peerOffer, h.scope());
  await h.runtime.dispatch({ op: 'capture.stop', operation: 'capture_retired_01' }, h.scope());
  assert.equal(h.peerClosed(), 0);
  await h.peerOptions().onObserved(h.peerOptions().helperTransport);
  await h.peerOptions().onPacket('fresh-packet', null, '123');
  assert.equal(h.peerRequests.at(-1).operation.action, 'packet');
  await h.runtime.stopAll();
});
test('native executor readiness is polled without optimistic packet admission', async () => {
  const h = setup(); await h.runtime.ready;
  let checks = 0;
  h.nativePeer(async operation => {
    if (operation.action === 'prepare') return { attempt: 'A'.repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'), profile: 'legacy', resources: false, resourceChannels: [], generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01' };
    if (operation.action === 'seal') return { transportSignature: 'B'.repeat(86) };
    if (operation.action === 'check') return { ready: ++checks >= 2 };
    return { ready: false, inputReady: false, inputAllowed: true };
  });
  await h.runtime.dispatch(peerOffer, h.scope());
  assert.equal(await h.peerOptions().onObserved(h.peerOptions().helperTransport), true);
  assert.equal(checks, 2);
  await h.runtime.stopAll();
});
test('owned peer uses native binding and one-shot transport seal before observed certificate admission', async () => {
  const h = setup(); await h.runtime.ready;
  const scope = h.scope();
  const result = await h.runtime.dispatch(peerOffer, scope);
  assert.equal(result.sdp, 'owned-answer'); assert.equal(result.transportSignature, 'B'.repeat(86));
  assert.equal(h.peerOptions().helperTransport, 'sha-256 ' + Array(32).fill('AB').join(':'));
  assert.equal(h.peerOptions().inputProfile, 'legacy');
  await h.peerOptions().onObserved(h.peerOptions().helperTransport);
  await h.peerOptions().onPacket('original-bytes', scope.signal, '123456789');
  assert.deepEqual(h.peerRequests.map(v => v.operation.action), ['prepare', 'seal', 'observed', 'packet']);
  assert.equal(h.peerRequests.at(-1).operation.ingressNs, '123456789');
  assert(h.peerRequests.every(v => v.document === 7 && v.operation.session === peerOffer.session));
  assert.equal(h.peerRequests[1].operation.ownFingerprint, 'sha-256 ' + Array(32).fill('CD').join(':'));
  await assert.rejects(h.runtime.dispatch(peerOffer, h.scope()), { code: 'stale-operation' });
  await h.runtime.stopAll(); assert.equal(h.peerClosed(), 1);
});
test('certificate observation racing answer signing waits for this exact seal', async () => {
  const h = setup(); await h.runtime.ready;
  const seal = deferred(), entered = deferred();
  h.nativePeer(async operation => {
    if (operation.action === 'prepare') return { attempt: 'A'.repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'), profile: 'legacy', resources: false, resourceChannels: [], generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01' };
    if (operation.action === 'seal') { entered.resolve(); await seal.promise; return { transportSignature: 'B'.repeat(86) }; }
    return { ready: true, inputReady: true, inputAllowed: true };
  });
  const offering = h.runtime.dispatch(peerOffer, h.scope());
  await entered.promise;
  let admitted = false;
  const observing = h.peerOptions().onObserved(h.peerOptions().helperTransport).then(() => { admitted = true; });
  await turn(); assert.equal(admitted, false);
  assert.equal(h.peerRequests.some(v => v.operation.action === 'observed'), false);
  seal.resolve(); await offering; await observing;
  assert.equal(admitted, true);
  await h.runtime.stopAll();
});
test('Stop fences the owned peer while a seal or native cleanup is still pending', async () => {
  const h = setup(); await h.runtime.ready;
  const seal = deferred(), entered = deferred();
  h.nativePeer(async operation => {
    if (operation.action === 'prepare') return { attempt: 'A'.repeat(43), helperTransport: 'sha-256 ' + Array(32).fill('AB').join(':'), profile: 'legacy', resources: false, resourceChannels: [], generation: 'G'.repeat(43), sourceOperation: 'capture_fixture_01' };
    if (operation.action === 'seal') { entered.resolve(); await seal.promise; return { transportSignature: 'B'.repeat(86) }; }
    return { ready: true, inputReady: true, inputAllowed: true };
  });
  const offering = assert.rejects(h.runtime.dispatch(peerOffer, h.scope()), { code: 'stopped' });
  await entered.promise;
  const observing = assert.rejects(h.peerOptions().onObserved(h.peerOptions().helperTransport), { code: 'stopped' });
  await h.runtime.dispatch({ op: 'peer.close', session: peerOffer.session }, h.scope());
  assert.equal(h.peerClosed(), 1);
  seal.resolve(); await offering; await observing;
  assert.equal(h.peerRequests.some(v => v.operation.action === 'observed'), false);
  await h.runtime.stopAll();
});
test('native refusal cannot create a peer, and document or source loss closes transport admission', async () => {
  const h = setup(); await h.runtime.ready;
  h.nativePeer(async () => { throw new NativeBridgeError('binding-mismatch'); });
  await assert.rejects(h.runtime.dispatch(peerOffer, h.scope()), { code: 'binding-mismatch' });
  assert.equal(h.peerOptions(), undefined);
  await h.runtime.stopAll();
  for (const reason of ['source', 'document']) {
    const h = setup(); await h.runtime.ready;
    await h.runtime.dispatch(peerOffer, h.scope());
    if (reason === 'source') await h.runtime.dispatch({ op: 'capture.stop', operation: 'capture_fixture_01' }, h.scope());
    else await assert.rejects(h.runtime.dispatch({ op: 'status' }, { ...h.scope(), generation: 8 }), { code: 'stale-operation' });
    assert.equal(h.peerClosed(), 1);
    await assert.rejects(h.peerOptions().onPacket('late-packet', null, '123'), { code: 'stopped' });
    await h.runtime.stopAll();
  }
});
test('qualified runtime verifies the selected physical display before publication, without first-monitor fallback', async () => {
  const h = setup(); await h.runtime.ready;
  const scope = h.scope();
  await h.runtime.dispatch({ op: 'hello' }, scope);
  await h.options().onSelect({ id: 'screen:2:0', display_id: '9' }, { publicOperation: 'capture_fixture_01' });
  assert.equal(h.selections[0].document, 7);
  assert.equal(JSON.stringify(h.selections[0].selection), JSON.stringify({ operation: 'capture_fixture_01', source: 'screen:2:0', display: '9',
    bounds: { x: -2000, y: 0, width: 2000, height: 1600, generation: 1 } }));
  await assert.rejects(h.options().onSelect({ id: 'screen:3:0', display_id: 'missing' }, { publicOperation: 'capture_fixture_02' }), { code: 'capture-unavailable' });
  assert.equal(h.selections.length, 1);
  await h.runtime.stopAll();
});
test('owned media route verification refuses a lost native source', async () => {
  const h = setup(); await h.runtime.ready;
  await h.runtime.dispatch({ op: 'hello' }, h.scope());
  await h.options().inspect([10000], 'capture_fixture_01');
  h.health(false);
  await assert.rejects(h.options().inspect([10000], 'capture_fixture_01'), { code: 'capture-unavailable' });
  await h.runtime.stopAll();
});

test('source stop waits for its native fence and does not end enrollment or the launch', async () => {
  const h = setup(); await h.runtime.ready;
  const scope = h.scope(); await h.runtime.dispatch({ op: 'hello' }, scope);
  const fence = deferred(); h.fence(fence);
  let completed = false;
  const work = h.runtime.dispatch({ op: 'capture.stop', operation: 'capture_fixture_01' }, h.scope()).then(() => { completed = true; });
  await turn(); assert.equal(completed, false); assert.equal(h.closed(), 0);
  fence.resolve(); await work;
  await h.runtime.dispatch({ op: 'status' }, scope);
  assert.equal(h.closed(), 0);
  await h.runtime.stopAll(); assert.equal(h.closed(), 1);
});
test('cancelled picker fences only its source and delayed selection cannot return success', async () => {
  const h = setup(); await h.runtime.ready;
  const selection = deferred(), scope = h.scope();
  h.onStart(async () => { await selection.promise; if (scope.signal.aborted) throw new NativeBridgeError('cancelled'); });
  const start = assert.rejects(h.runtime.dispatch({ op: 'capture.start', operation: 'capture_fixture_01' }, scope), { code: 'cancelled' });
  await turn(); scope.abort.abort(); selection.resolve(); await start;
  assert(h.requests.some(value => value.request.op === 'capture.stop'));
  assert.equal(h.closed(), 0);
  await h.runtime.dispatch({ op: 'status' }, h.scope());
  await h.runtime.stopAll();
});
test('native capture refusal closes the qualified runtime without opening a picker', async () => {
  const h = setup({ enabled: false });
  await assert.rejects(h.runtime.ready, { code: 'capture-unavailable' });
  await h.runtime.stopAll(); assert.equal(h.options(), undefined); assert.equal(h.closed(), 1);
});
test('native hierarchy loss immediately tears down owned media while cleanup is pending', async () => {
  const h = setup(); await h.runtime.ready;
  await h.runtime.dispatch({ op: 'capture.start', operation: 'capture_fixture_01' }, h.scope());
  assert.equal(h.disposed(), 0);
  h.lose();
  assert.equal(h.disposed(), 1);
  await assert.rejects(h.runtime.dispatch({ op: 'status' }, h.scope()), { code: 'stopped' });
  await h.runtime.stopAll();
});
test('an early source stop forbids a delayed start with the same operation ID', async () => {
  const h = setup(); await h.runtime.ready;
  await h.runtime.dispatch({ op: 'capture.stop', operation: 'capture_fixture_01' }, h.scope());
  await assert.rejects(h.runtime.dispatch({ op: 'capture.start', operation: 'capture_fixture_01' }, h.scope()), { code: 'stale-operation' });
  assert.equal(h.requests.filter(v => v.request.op === 'capture.start').length, 0);
  await h.runtime.stopAll();
});
test('source cancellation tombstones are bounded and exhaustion closes the runtime', async () => {
  const h = setup(); await h.runtime.ready;
  for (let n = 0; n < 128; n++) await h.runtime.dispatch({ op: 'capture.stop', operation: 'capture_fixture_' + n }, h.scope());
  await assert.rejects(h.runtime.dispatch({ op: 'capture.stop', operation: 'capture_overflow' }, h.scope()), { code: 'stopped' });
  await h.runtime.stopAll(); assert.equal(h.closed(), 1);
});

test('a resource-only session is natively bootstrapped before prepare without fabricating input or an ACK', async () => {
  const h = setup(); await h.runtime.ready;
  let attempts = 0;
  h.nativePeer(async operation => {
    assert.equal(operation.action, 'prepare');
    throw new NativeBridgeError(++attempts === 1 ? 'binding-mismatch' : 'transport-mismatch');
  });
  h.bootstrap(async () => ({}));
  const scope = h.scope();
  await assert.rejects(h.runtime.dispatch(peerOffer, scope), { code: 'transport-mismatch' });
  assert.equal(h.bootstraps.length, 1);
  assert.deepEqual(h.bootstraps[0], [peerOffer.session, peerOffer.grantId, scope.generation, scope.signal]);
  assert.equal(attempts, 2); assert.equal(h.peerOptions(), undefined);
  assert.equal(h.requests.some(v => v.request.op === 'grant.offer'), false);
  await h.runtime.stopAll();
});
