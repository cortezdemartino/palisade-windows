'use strict';
// Trusted main only. Version 3 retains endpoint/process cleanup ownership.
// Public builds stay inactive; no hosted renderer imports this module.
const { spawn } = require('node:child_process');
const { randomBytes } = require('node:crypto');
const { TextDecoder } = require('node:util');
const { verifyGuardian } = require('./guardian.cjs');
const nativeProtocol = require('./native-protocol.cjs');
const privatePeer = require('./private-peer.cjs');
const extension = require('./native-extension.cjs');
// Highest extension version the pinned Web contract defines (4 once the shared-control contract is synced).
const EXT_MAX_VERSION = extension.EXT_VERSION_4 || extension.EXT_VERSION_3;
const PROTOCOL = 'palisade.assist.live', MAX_FRAME = 65_536, CAPACITY = 8;
const decoder = new TextDecoder('utf-8', { fatal: true });
const exact = (v, fields) => v && typeof v === 'object' && !Array.isArray(v) &&
  Object.keys(v).sort().join(',') === fields.sort().join(',');
const unavailable = () => Object.assign(Error('Assist native channel unavailable'), { code: 'assist-native-unavailable' });
const incomplete = () => Object.assign(Error('Assist native cleanup unproven'), { code: 'assist-cleanup-incomplete' });

async function openLiveChannel({ binary, manifestFile, lifecycle, probe = false, ownedTree = false, endpoint = false, signal } = {}) {
  if (!lifecycle || typeof lifecycle.hold !== 'function' || typeof probe !== 'boolean' || typeof ownedTree !== 'boolean' ||
      typeof endpoint !== 'boolean' || (endpoint && !ownedTree) ||
      (signal && (typeof signal.addEventListener !== 'function' || typeof signal.removeEventListener !== 'function'))) throw unavailable();
  let child = null, launched = false, spawning = true, revoked = false, failed = false,
    closed = false, writeBlocked = false, terminal = false, sequence = 0, heartbeat;
  let resolveExit, rejectExit;
  const exited = new Promise((resolve, reject) => { resolveExit = resolve; rejectExit = reject; });
  void exited.catch(() => {});
  const abort = new AbortController(), pending = new Map(), challenge = randomBytes(32).toString('base64url');
  let buffered = Buffer.alloc(0);
  const version = endpoint ? 3 : ownedTree ? 2 : 1;
  const scope = endpoint ? 'endpoint-and-process-exit' : ownedTree ? 'channel-and-process-exit' : 'channel-only';
  const mode = endpoint ? (probe ? 'tree-endpoint-probe' : 'tree-endpoint') : ownedTree ? (probe ? 'tree-live-probe' : 'tree-live') : (probe ? 'live-probe' : 'live');
  const holder = lifecycle.hold({ revoke, wait: () => exited });
  const externalAbort = () => revoke();
  signal?.addEventListener('abort', externalAbort, { once: true });
  // Ownership precedes verification/spawn. If global quit wins, spawning is
  // forbidden; the holder remains until that no-child outcome is established.
  if (holder.signal.aborted || signal?.aborted) revoke();
  void exited.then(() => holder.finish('channel-exited'), () => {}).catch(() => {});
  void exited.finally(() => { clearInterval(heartbeat); signal?.removeEventListener('abort', externalAbort); }).catch(() => {});

  function rejectPending() {
    for (const entry of pending.values()) {
      clearTimeout(entry.timer);
      if (!entry.done) { entry.done = true; entry.reject(unavailable()); }
    }
  }
  function revoke() {
    if (revoked) return;
    revoked = true;
    clearInterval(heartbeat);
    abort.abort();
    rejectPending();
    if (!child || closed) return;
    if (failed || writeBlocked || child.stdin.destroyed) {
      // EOF/watchdog performs native revocation even when a write cannot drain.
      // Never kill a cleanup holder or stop draining its output.
      child.stdin.destroy();
      return;
    }
    void send({ type: 'shutdown' }, 0, true).catch(() => {});
  }
  function poison() {
    failed = true;
    if (!revoked) revoke();
    else child?.stdin.destroy();
  }
  function send(command, timeoutMs = 2500, safety = false, requestSignal) {
    if (requestSignal?.aborted) return Promise.reject(new nativeProtocol.NativeBridgeError('cancelled'));
    if (closed || !child || (!safety && revoked) || sequence >= 0xffffffff || writeBlocked ||
        pending.size >= (endpoint ? 17 : 10) || (endpoint && command.type !== 'shutdown' && pending.size >= 16) ||
        (command.type === 'peer' && command.operation.action !== 'close' && [...pending.values()].filter(v => v.type === 'peer' && v.operation.action !== 'close').length >= 4) ||
        (!safety && command.type !== 'peer' && [...pending.values()].filter(v => !v.safety && !['pulse', 'shutdown', 'peer'].includes(v.type)).length >= CAPACITY)) return Promise.reject(unavailable());
    const bytes = Buffer.from(JSON.stringify({ sequence, command }));
    if (!bytes.length || bytes.length > MAX_FRAME) return Promise.reject(unavailable());
    const id = sequence++, prefix = Buffer.alloc(4); prefix.writeUInt32LE(bytes.length);
    let resolve, reject;
    const answer = new Promise((done, fail) => { resolve = done; reject = fail; });
    const entry = { type: command.type, safety, document: command.document, version: command.version, operation: command.operation, release: command.release, resolve, reject, done: false, timer: null };
    pending.set(id, entry);
    if (timeoutMs) entry.timer = setTimeout(() => {
      if (entry.done) return;
      entry.done = true; entry.reject(unavailable()); revoke();
    }, timeoutMs);
    try {
      if (!child.stdin.write(Buffer.concat([prefix, bytes]))) writeBlocked = true;
    } catch { poison(); }
    if (requestSignal) {
      // Keep this narrow cancellation binding through the public ACK-delivery
      // race. A completed consent retains its original native request flag.
      const cancel = () => { void send({ type: 'cancel-native', target: id }, 2500, true).catch(() => { revoke(); }); };
      requestSignal.addEventListener('abort', cancel, { once: true });
      if (requestSignal.aborted) cancel();
    }
    return answer;
  }
  function validate(entry, result) {
    if (endpoint && entry.type === 'resource-text') {
      if (!exact(result, ['type', 'document', 'answer']) || result.type !== 'resource-text' || result.document !== entry.document) return false;
      const value = result.answer;
      if (value?.outcome === 'error') return privatePeer.answer(value, 'text');
      if (!exact(value, ['outcome', 'result']) || value.outcome !== 'ok') return false;
      if (['verify-send', 'image-chunk', 'image-cancel', 'image-verify-frame', 'file-verify', 'file-verify-frame'].includes(entry.operation.action)) return exact(value.result, []);
      if (['image-send', 'file-send', 'file-dequeue', 'file-resume'].includes(entry.operation.action)) return exact(value.result, ['packet', 'transfer']) &&
        typeof value.result.packet === 'string' && Buffer.byteLength(value.result.packet) <= 2048 &&
        typeof value.result.transfer === 'string' && /^[A-Za-z0-9_-]{8,128}$/.test(value.result.transfer);
      if (entry.operation.action === 'image-peer') return exact(value.result, ['accepted', 'receipt']) &&
        typeof value.result.accepted === 'boolean' &&
        [null, 'verified', 'saved', 'integrity-failure', 'rejected', 'cancelled'].includes(value.result.receipt);
      if (['file-queue', 'file-drop', 'file-interrupt'].includes(entry.operation.action)) return exact(value.result, ['transfers']) &&
        Array.isArray(value.result.transfers) && (entry.operation.action === 'file-interrupt' || value.result.transfers.length > 0) && value.result.transfers.length <= 32 &&
        new Set(value.result.transfers).size === value.result.transfers.length &&
        value.result.transfers.every(id => typeof id === 'string' && /^[A-Za-z0-9_-]{16,128}$/.test(id));
      if (['file-cancel', 'file-chunk'].includes(entry.operation.action)) return exact(value.result, ['packet']) &&
        (value.result.packet === null || typeof value.result.packet === 'string' && Buffer.byteLength(value.result.packet) <= 2048);
      if (['file-peer', 'file-save'].includes(entry.operation.action)) return (exact(value.result, ['packet', 'state']) || exact(value.result, ['packet', 'state', 'offset']) &&
         Number.isSafeInteger(value.result.offset) && value.result.offset >= 0 && value.result.offset <= 256 * 1024 * 1024) &&
        (value.result.packet === null || typeof value.result.packet === 'string' && Buffer.byteLength(value.result.packet) <= 2048) &&
        ['receiving', 'sending', 'verified', 'saved', 'rejected', 'cancelled', 'integrity-failure'].includes(value.result.state);
      if (entry.operation.action === 'sync-on') return exact(value.result, ['capability']) &&
        ['clipboard_to_guest', 'clipboard_to_host'].includes(value.result.capability);
      if (entry.operation.action === 'sync-peer') return exact(value.result, []);
      if (['sync-poll', 'sync-off-packet'].includes(entry.operation.action)) return exact(value.result, ['packet']) &&
        (value.result.packet === null || typeof value.result.packet === 'string' &&
          value.result.packet.length <= 16384 && Buffer.byteLength(value.result.packet) <= 65536);
      if (['image-next', 'file-next'].includes(entry.operation.action)) return exact(value.result, ['packet', 'frame']) &&
        (value.result.frame === null && typeof value.result.packet === 'string' && Buffer.byteLength(value.result.packet) <= 2048 ||
          value.result.packet === null && typeof value.result.frame === 'string' && /^[A-Za-z0-9+/]+={0,2}$/.test(value.result.frame) &&
          value.result.frame.length <= 43700 && Buffer.from(value.result.frame, 'base64').length >= 5 &&
          Buffer.from(value.result.frame, 'base64').length <= 32772);
      if (['image-offer', 'image-finish', 'image-local-cancel'].includes(entry.operation.action))
        return exact(value.result, ['packet']) && typeof value.result.packet === 'string' &&
          Buffer.byteLength(value.result.packet) <= 2048 && value.result.packet.length > 0;
      const record = value.result;
      return exact(record, ['transfer', 'bytes', 'packet']) && typeof record.transfer === 'string' && /^[A-Za-z0-9_-]{8,128}$/.test(record.transfer) &&
        Number.isInteger(record.bytes) && record.bytes > 0 && record.bytes <= 65536 &&
        (entry.operation.action === 'receive' ? record.packet === null : typeof record.packet === 'string' && record.packet.length > 0 && record.packet.length <= 16384 && Buffer.byteLength(record.packet) <= 65536);
    }
    if (endpoint && entry.type === 'peer-ice') {
      if (!exact(result, ['type', 'document', 'answer']) || result.type !== 'peer-ice' || result.document !== entry.document) return false;
      const value = result.answer;
      if (value?.outcome === 'error') return privatePeer.answer(value, 'ice');
      if (!exact(value, ['outcome', 'result']) || value.outcome !== 'ok') return false;
      try { require('./remote-input-policy.cjs').iceConfiguration(value.result); return true; } catch { return false; }
    }
    if (endpoint && entry.type === 'resource-session') return exact(result, ['type', 'document', 'answer']) &&
      result.type === 'resource-session' && result.document === entry.document && privatePeer.answer(result.answer, 'close');
    if (endpoint && entry.type === 'cancel-native') return exact(result, ['type', 'cancelled']) &&
      result.type === 'cancel-native' && typeof result.cancelled === 'boolean';
    if (endpoint && entry.type === 'extension') {
      if (!exact(result, ['type', 'document', 'answer']) || result.type !== 'extension' || result.document !== entry.document) return false;
      const answer = result.answer;
      if (!exact(answer, answer?.outcome === 'ok' ? ['outcome', 'result'] : ['outcome', 'code'])) return false;
      try {
        const parsed = extension.parseExtResponse({ p: extension.EXT_PROTOCOL, v: entry.operation.op === 'ext.hello' ? 1 : entry.version,
          id: 'private_reply', ...(answer.outcome === 'ok' ? { ok: true, result: answer.result } : { ok: false, error: answer.code }) },
          entry.operation.op, entry.operation.op === 'ext.hello' ? EXT_MAX_VERSION : entry.version);
        return answer.outcome === 'error' || (answer.outcome === 'ok' &&
          (entry.operation.op !== 'ext.hello' || entry.operation.versions.includes(parsed.result.version)));
      } catch { return false; }
    }
    if (endpoint && entry.type === 'peer') return exact(result, ['type', 'document', 'answer']) &&
      result.type === 'peer' && result.document === entry.document && privatePeer.answer(result.answer, entry.operation.action);
    if (endpoint && entry.type === 'capture-setup') return exact(result, ['type', 'enabled']) && result.type === entry.type && typeof result.enabled === 'boolean';
    if (endpoint && entry.type === 'capture-health') return exact(result, ['type', 'live']) && result.type === entry.type && typeof result.live === 'boolean';
    if (endpoint && entry.type === 'capture-source') return exact(result, ['type', 'accepted']) && result.type === entry.type && typeof result.accepted === 'boolean';
    if (endpoint && entry.type === 'inspect-local-ice') return exact(result, ['type', 'candidates']) && result.type === 'local-ice' &&
      Array.isArray(result.candidates) && result.candidates.length <= 64 && result.candidates.every(v => exact(v, ['port', 'address']) &&
      Number.isInteger(v.port) && v.port > 0 && v.port <= 65535 && typeof v.address === 'string' && /^\d{1,3}(\.\d{1,3}){3}$/.test(v.address));
    if (entry.type === 'native' && endpoint) {
      if (!exact(result, ['type', 'document', 'answer']) || result.type !== 'native' || result.document !== entry.document) return false;
      const answer = result.answer;
      if (!answer || !['ok', 'error'].includes(answer.outcome) ||
          !exact(answer, answer.outcome === 'ok' ? ['outcome', 'result'] : ['outcome', 'code'])) return false;
      try {
        nativeProtocol.parseResponse({ p: nativeProtocol.NATIVE_PROTOCOL, v: 1, id: 'private_reply',
          ...(answer.outcome === 'ok' ? { ok: true, result: answer.result } : { ok: false, error: answer.code }) }, entry.operation.op);
        return true;
      } catch { return false; }
    }
    if (entry.type === 'hello') return exact(result, ['type', 'protocol', 'version', 'challenge', 'mode', 'nativeInput', 'cleanupScope']) &&
      result.type === 'hello' && result.protocol === PROTOCOL && result.version === version && result.challenge === challenge &&
      result.mode === mode && result.nativeInput === false && result.cleanupScope === scope;
    if (entry.type === 'status') return exact(result, ['type', 'state', 'authority']) && result.type === 'status' &&
      ['inactive', 'revoked'].includes(result.state) && result.authority === 'none';
    if (entry.type === 'shutdown') return exact(result, ['type', 'challenge', 'scope']) && result.type === 'cleanup-complete' &&
      result.challenge === challenge && result.scope === scope;
    if (entry.type === 'probe-executor' && endpoint && probe) return exact(result, ['type', 'pid', 'coordinator', 'released']) && result.type === entry.type &&
      result.released === entry.release && Number.isInteger(result.pid) && result.pid > 0 && Number.isInteger(result.coordinator) && result.coordinator > 0 && result.pid !== result.coordinator;
    if (entry.type === 'probe-executor-cancel' && endpoint && probe) return exact(result, ['type', 'pid', 'coordinator']) && result.type === entry.type &&
      Number.isInteger(result.pid) && result.pid > 0 && Number.isInteger(result.coordinator) && result.coordinator > 0 && result.pid !== result.coordinator;
    if (entry.type === 'probe-stop-holder' && ownedTree && probe) return exact(result, ['type', 'pid', 'coordinator']) && result.type === entry.type &&
      Number.isInteger(result.pid) && result.pid > 0 && Number.isInteger(result.coordinator) && result.coordinator > 0 && result.pid !== result.coordinator;
    return ['pulse', 'probe-wait', ...(ownedTree && probe ? ['probe-descendant'] : [])].includes(entry.type) && exact(result, ['type']) && result.type === entry.type;
  }
  function accept(bytes) {
    let message;
    try {
      const text = decoder.decode(bytes);
      message = JSON.parse(text);
      // The closed native reply vocabulary is UTF-8 and emitted compactly by
      // serde. Refuse duplicate fields, ambiguous encodings and trailing data.
      if (JSON.stringify(message) !== text) throw unavailable();
    } catch { poison(); return; }
    if (terminal || !exact(message, ['sequence', 'result']) || !Number.isInteger(message.sequence) ||
        message.sequence < 0 || message.sequence >= 0xffffffff) { poison(); return; }
    const entry = pending.get(message.sequence);
    if (!entry || !validate(entry, message.result)) { poison(); return; }
    pending.delete(message.sequence); clearTimeout(entry.timer);
    if (entry.type === 'shutdown') terminal = true;
    if (!entry.done) { entry.done = true; entry.resolve(message.result); }
  }
  function onData(chunk) {
    if (failed || closed) return; // The stream remains drained, with no retained payloads.
    let offset = 0;
    while (offset < chunk.length && !failed) {
      const needed = buffered.length < 4 ? 4 - buffered.length : buffered.readUInt32LE(0) + 4 - buffered.length;
      const length = Math.min(needed, chunk.length - offset);
      buffered = Buffer.concat([buffered, chunk.subarray(offset, offset + length)]); offset += length;
      if (buffered.length < 4) continue;
      const size = buffered.readUInt32LE(0);
      if (!size || size > MAX_FRAME) { poison(); return; }
      if (buffered.length === size + 4) { const bytes = buffered.subarray(4); buffered = Buffer.alloc(0); accept(bytes); }
    }
  }
  try {
    const manifest = await verifyGuardian(binary, manifestFile);
    if (revoked || holder.signal.aborted || signal?.aborted) throw unavailable();
    if (ownedTree && (!manifest || !Number.isSafeInteger(manifest.size) || !/^[a-f0-9]{64}$/.test(manifest.sha256))) throw unavailable();
    child = spawn(binary, ['--' + mode, String(process.pid), ...(ownedTree ? [String(manifest.size), manifest.sha256] : [])], {
      // Skip libuv's kill-on-parent-exit job. The retained native monitor must
      // survive an application crash long enough to fence and join cleanup.
      // Keep its pipes and lifecycle reference; never unref this child.
      detached: true, windowsHide: true, stdio: ['pipe', 'pipe', 'pipe'], shell: false,
    });
    child.once('spawn', () => { launched = true; });
    child.once('exit', () => { if (!revoked) poison(); });
    child.on('error', poison);
    child.stdin.on('error', poison);
    child.stdin.on('drain', () => { writeBlocked = false; });
    child.stdout.on('error', poison);
    child.stderr.on('error', () => {});
    child.stderr.resume(); // Fixed native error codes are not authority or cleanup proof.
    child.stdout.on('data', onData);
    child.once('close', (code, exitSignal) => {
      closed = true;
      clearInterval(heartbeat); abort.abort(); rejectPending();
      // Exit alone is never cleanup proof. A future active-mode scope requires
      // retained authenticated descendant ownership, beyond this channel proof.
      if ((!launched && child.pid == null) ||
          (launched && code === 0 && exitSignal === null && terminal && !failed && buffered.length === 0)) resolveExit();
      else rejectExit(incomplete());
    });
    spawning = false;
    await send({ type: 'hello', protocol: PROTOCOL, version, challenge });
    if (revoked || closed) throw unavailable();
    heartbeat = setInterval(() => {
      if (revoked || closed || [...pending.values()].some(v => v.type === 'pulse')) return;
      void send({ type: 'pulse' }).catch(() => { revoke(); });
    }, 1000);
    heartbeat.unref?.();
    const api = { status: () => send({ type: 'status' }), revoke,
      close: () => holder.finish('channel-close'), wait: () => exited, signal: abort.signal, pid: child.pid };
    if (endpoint) api.request = (request, document, requestSignal) => {
      try {
        const canonical = nativeProtocol.parseRequest(request);
        if (canonical.op === 'stop' || !Number.isInteger(document) || document < 0 || document >= 0xffffffff) throw unavailable();
        const { p, v, id, ...operation } = canonical;
        if (revoked) throw unavailable();
        return send({ type: 'native', document, operation }, nativeProtocol.NATIVE_LIMITS.requestTimeoutMs,
          ['capture.stop', 'capture.cancel', 'peer.close'].includes(operation.op), operation.op === 'grant.offer' ? requestSignal : undefined).then(reply => {
          if (reply.answer.outcome === 'error') throw new nativeProtocol.NativeBridgeError(reply.answer.code);
          return reply.answer.result;
        });
      } catch (error) { return Promise.reject(error); }
    };
    if (endpoint) {
      api.resourceText = (session, attempt, operation, document, requestSignal) => {
        const keys = operation?.action === 'send' ? ['action', 'grantId', 'version'] : ['action', 'text'];
        if (!privatePeer.operation({ action: 'check', session, attempt }) || !Number.isInteger(document) || document < 0 || document >= 0xffffffff || revoked ||
            !exact(operation, keys) || !['send', 'receive', 'verify-send', 'image-offer', 'image-chunk', 'image-finish', 'image-cancel',
              'image-send', 'image-peer', 'image-next', 'image-verify-frame', 'image-local-cancel', 'sync-on', 'sync-peer', 'sync-poll', 'sync-off-packet', 'file-send', 'file-peer', 'file-chunk', 'file-next', 'file-verify',
              'file-verify-frame', 'file-cancel', 'file-queue', 'file-drop', 'file-dequeue', 'file-save', 'file-interrupt', 'file-resume'].includes(operation.action) ||
            (operation.action === 'send' ? !Number.isInteger(operation.version) || operation.version < 1 || operation.version > 3 ||
              typeof operation.grantId !== 'string' || !/^[A-Za-z0-9_-]{8,128}$/.test(operation.grantId) :
              typeof operation.text !== 'string' || !operation.text ||
              operation.text.length > (['image-chunk', 'image-verify-frame', 'file-chunk', 'file-verify-frame'].includes(operation.action) ? 45000 : 16384) ||
              Buffer.byteLength(operation.text) > 65536)) return Promise.reject(unavailable());
        return send({ type: 'resource-text', session, attempt, operation, document }, nativeProtocol.NATIVE_LIMITS.requestTimeoutMs, false, requestSignal).then(reply => {
          if (reply.answer.outcome === 'error') throw new nativeProtocol.NativeBridgeError(reply.answer.code);
          return reply.answer.result;
        });
      };
      api.peerIce = (session, attempt, document, requestSignal) => {
        if (!privatePeer.operation({ action: 'check', session, attempt }) || !Number.isInteger(document) || document < 0 || document >= 0xffffffff || revoked)
          return Promise.reject(unavailable());
        return send({ type: 'peer-ice', session, attempt, document }, 10000, false, requestSignal).then(reply => {
          if (reply.answer.outcome === 'error') throw new nativeProtocol.NativeBridgeError(reply.answer.code);
          return reply.answer.result;
        });
      };
      api.resourceSession = (session, grantId, document, requestSignal) => {
        if (!privatePeer.operation({ action: 'prepare', session, grantId }) || !Number.isInteger(document) || document < 0 || document >= 0xffffffff || revoked)
          return Promise.reject(unavailable());
        return send({ type: 'resource-session', session, grantId, document }, nativeProtocol.NATIVE_LIMITS.requestTimeoutMs, false, requestSignal).then(reply => {
          if (reply.answer.outcome === 'error') throw new nativeProtocol.NativeBridgeError(reply.answer.code);
          return reply.answer.result;
        });
      };
      api.extension = (request, document) => {
        try {
          const canonical = extension.parseExtRequest(request, request.v);
          if (!Number.isInteger(document) || document < 0 || document >= 0xffffffff || revoked) throw unavailable();
          const { p, v, id, ...operation } = canonical;
          return send({ type: 'extension', document, version: v, operation }, nativeProtocol.NATIVE_LIMITS.requestTimeoutMs,
            extension.isExtSafety(operation.op, operation)).then(reply => {
              if (reply.answer.outcome === 'error') throw new extension.ExtBridgeError(reply.answer.code);
              return reply.answer.result;
            });
        } catch (error) { return Promise.reject(error); }
      };
      api.peer = (operation, document) => {
        if (!privatePeer.operation(operation) || !Number.isInteger(document) || document < 0 || document >= 0xffffffff || revoked)
          return Promise.reject(unavailable());
        return send({ type: 'peer', document, operation }, ['prepare', 'observed'].includes(operation.action) ? 10000 : 2500, operation.action === 'close').then(reply => {
          if (reply.answer.outcome === 'error') throw new nativeProtocol.NativeBridgeError(reply.answer.code);
          return reply.answer.result;
        });
      };
      api.configureCapture = enabled => typeof enabled === 'boolean' ? send({ type: 'capture-setup', enabled }).then(v => v.enabled) : Promise.reject(unavailable());
      api.selectCapture = (selection, document) => {
        if (!Number.isInteger(document) || document < 0 || document >= 0xffffffff) return Promise.reject(unavailable());
        // This request now includes a guarded native human confirmation (60s),
        // not just a quick geometry check. Source Stop still bypasses this lane.
        return send({ type: 'capture-source', document, selection }, 65000).then(v => {
          if (!v.accepted) throw new nativeProtocol.NativeBridgeError('capture-unavailable');
        });
      };
      api.captureHealth = (operation, document) => typeof operation === 'string' && /^[A-Za-z0-9_-]{8,128}$/.test(operation) &&
        Number.isInteger(document) && document >= 0 && document < 0xffffffff && !revoked
        ? send({ type: 'capture-health', operation, document }, 2500, true).then(v => v.live) : Promise.reject(unavailable());
      api.inspectLocalIce = ports => Array.isArray(ports) && ports.length > 0 && ports.length <= 64 &&
        new Set(ports).size === ports.length && ports.every(v => Number.isInteger(v) && v > 0 && v <= 65535)
        && !revoked ? send({ type: 'inspect-local-ice', ports }, 2500, true).then(v => ({ candidates: v.candidates })) : Promise.reject(unavailable());
    }
    if (probe) api.probeWait = milliseconds => Number.isInteger(milliseconds) && milliseconds > 0 && milliseconds <= 10_000
      ? send({ type: 'probe-wait', milliseconds }, 12_000) : Promise.reject(unavailable());
    if (probe && ownedTree) api.probeDescendant = milliseconds => Number.isInteger(milliseconds) && milliseconds > 0 && milliseconds <= 2000
      ? send({ type: 'probe-descendant', milliseconds }) : Promise.reject(unavailable());
    if (probe && ownedTree) api.probeStopHolder = () => send({ type: 'probe-stop-holder' });
    if (probe && endpoint) api.probeExecutor = release => typeof release === 'boolean' ? send({ type: 'probe-executor', release }, 10_000) : Promise.reject(unavailable());
    if (probe && endpoint) api.probeExecutorCancel = () => send({ type: 'probe-executor-cancel' }, 10_000);
    return Object.freeze(api);
  } catch (error) {
    revoke();
    if (!child && spawning) { spawning = false; closed = true; resolveExit(); }
    throw error;
  }
}
module.exports = { openLiveChannel, PROTOCOL, MAX_FRAME };
