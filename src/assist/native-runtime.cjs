'use strict';
// One retained native hierarchy per desktop launch. A lost document ends it;
// no renderer action can replace its signer or restore its authority.
const { openLiveChannel } = require('./live-channel.cjs');
const { NativeBridgeError } = require('./native-protocol.cjs');
const { ExtBridgeError, EXT_ERRORS } = require('./native-extension.cjs');
const { createFileLane } = require('./file-lane.cjs');
const { randomBytes } = require('node:crypto');
const { Buffer } = require('node:buffer');
const { performance } = require('node:perf_hooks');
const { setTimeout: pause } = require('node:timers/promises');
const launches = new WeakSet();
function createNativeRuntime({ lifecycle, binary, manifestFile, probe = false, captureOptions = null, onStatus = () => {} }) {
  if (!lifecycle || launches.has(lifecycle)) throw Error('Assist runtime already reserved');
  launches.add(lifecycle);
  let ended = false, failed = false, closing = null, document = null;
  let extendedClipboard = null;
  const canReceiveImages = () => captureOptions?.clipboardImageReceive === true || extendedClipboard?.clipboardImage === true;
  const canTransferFiles = () => extendedClipboard?.files === true;
  const canSyncClipboard = () => captureOptions?.clipboardSync === true || extendedClipboard?.clipboardSync === true;
  const report = text => { try { onStatus(text); } catch {} };
  const imageStatus = (emit, session, progress, state) => {
    if (!progress || !Number.isSafeInteger(progress.total) || progress.total < 1 || progress.total > 16 * 1024 * 1024) return;
    emit?.({ event: 'resource.status', session, kind: 'image', reason: null, resumable: false,
      ...progress, bytes: Math.min(progress.bytes, progress.total), state });
  };
  report('Starting native endpoint');
  const opening = openLiveChannel({ lifecycle, binary, manifestFile, probe, ownedTree: true, endpoint: true });
  let publication = null, sourceGeneration = 0;
  const sourceFences = new Map();
  const inputFences = new Map();
  const peers = new Map();
  function endSync(entry, id) {
    const sync = entry.sync?.get(id);
    if (!sync) return null;
    entry.sync.delete(id);
    sync.cancel.abort();
    clearInterval(sync.timer);
    return sync;
  }
  const replacements = new Set();
  function fenceOwnedPeer(session, entry) {
    entry.closed = true;
    entry.fileLane?.close();
    if (entry.fence) return entry.fence;
    if (!entry.attempt) return Promise.resolve();
    // An old transport can only stop its own native generation. In particular,
    // a delayed close cannot revoke a freshly approved successor in this session.
    entry.fence = opening.then(channel => channel.peer({ action: 'close', session, attempt: entry.attempt }, document));
    void entry.fence.catch(() => { void stopAll().catch(() => {}); });
    return entry.fence;
  }
  const closePeers = operation => { for (const entry of peers.values()) {
    if (operation !== undefined && entry.sourceOperation !== operation) continue;
    entry.closed = true; void entry.peer?.close('stopped').catch(() => {});
  } };
  const fenceInput = session => {
    if (!inputFences.has(session) && inputFences.size >= 128) {
      failed = true; void stopAll().catch(() => {});
      return Promise.reject(new NativeBridgeError('stopped'));
    }
    const entry = peers.get(session);
    if (entry) {
      entry.inputClosed = true;
      entry.peer?.fenceInput();
      if (!entry.resources) { entry.closed = true; void entry.peer?.close('stopped').catch(() => {}); }
    }
    const work = opening.then(channel => channel.request({ p: 'palisade.assist.native', v: 1,
      id: randomBytes(16).toString('hex'), op: 'peer.close', session }, document));
    inputFences.set(session, work);
    void work.catch(() => { void stopAll().catch(() => {}); });
    return work;
  };
  const fenceSource = operation => {
    if (sourceFences.has(operation)) return sourceFences.get(operation);
    if (sourceFences.size >= 128) {
      failed = true; void stopAll().catch(() => {});
      return Promise.reject(new NativeBridgeError('stopped'));
    }
    // A source is native-bound to its sessions. Close transport admission before
    // waiting for the native source fence and retained input cleanup.
    closePeers(operation);
    // Send on the reserved safety budget; do not wait for the ordinary worker.
    const work = opening.then(channel => channel.request({ p: 'palisade.assist.native', v: 1,
      id: randomBytes(16).toString('hex'), op: 'capture.stop', operation }, document));
    sourceFences.set(operation, work);
    void work.catch(() => { void stopAll().catch(() => {}); });
    return work;
  };
  const configured = opening.then(async channel => {
    if (!captureOptions) return;
    if (!await channel.configureCapture(true)) throw new NativeBridgeError('capture-unavailable');
    if (ended) return;
    const { createCapturePublication } = require('./capture-publication.cjs');
    publication = createCapturePublication({ ...captureOptions, enabled: true,
      inspect: async (ports, operation) => {
        if (operation && !await channel.captureHealth(operation, document)) throw new NativeBridgeError('capture-unavailable');
        return channel.inspectLocalIce(ports);
      },
      onCaptureState: state => report({ picking: 'Awaiting source selection', live: 'Source ready; awaiting media publication',
        bound: 'Publication reported; awaiting peer verification', stopping: 'Stopping sharing; cleanup pending',
        stopped: 'Sharing stopped',
        failed: 'Capture source unavailable', cancelled: 'Sharing cancelled' }[state]),
      onSelect: async (selected, { publicOperation }) => {
        if (ended || failed) throw new NativeBridgeError('stopped');
        let bounds = null;
        const generation = ++sourceGeneration;
        if (selected.id.startsWith('screen:')) {
          const display = captureOptions.screen.getAllDisplays().find(value => String(value.id) === selected.display_id);
          if (!display) throw new NativeBridgeError('capture-unavailable');
          const physical = captureOptions.screen.dipToScreenRect(null, display.bounds);
          bounds = { ...physical, generation };
        }
        await channel.selectCapture({ operation: publicOperation, source: selected.id,
          display: selected.display_id || null, bounds }, document);
        if (ended || failed) throw new NativeBridgeError('stopped');
      },
      onInvalidate: (_snapshot, context) => fenceSource(context.operation),
      onFatal: () => { void stopAll().catch(() => {}); },
    });
  });
  void configured.catch(() => { failed = true; void stopAll().catch(() => {}); });
  void opening.then(channel => {
    if (!ended) report('Enrollment required');
    const lost = () => { void stopAll().catch(() => {}); };
    channel.signal?.addEventListener('abort', lost, { once: true });
    if (channel.signal?.aborted) lost();
    void channel.wait().then(() => {
      ended = true; stopMedia(); report('Session ended');
    }, () => {
      failed = true; ended = true; stopMedia(); report('Cleanup failed');
    }).finally(() => channel.signal?.removeEventListener('abort', lost)).catch(() => {});
  }, () => { failed = true; report('Native endpoint unavailable'); });
  function stopMedia() {
    closePeers();
    try { publication?.dispose(); } catch { failed = true; }
  }
  async function offerPeer(channel, request, scope, own) {
    const previous = peers.get(request.session);
    if (replacements.has(request.session) || (!previous && peers.size >= 16))
      throw new NativeBridgeError('stale-operation');
    if (previous && !previous.closed) {
      if (!previous.attempt || !previous.resources || !previous.inputClosed || previous.grantId === request.grantId)
        throw new NativeBridgeError('stale-operation');
      replacements.add(request.session);
      try {
        // Closing is committed by native validation of this exact old attempt and
        // the current signed grant for a missing lane. It cannot preserve live input.
        await channel.peer({ action: 'resource-replace', session: request.session,
          attempt: previous.attempt, grantId: request.grantId }, scope.generation);
        previous.replacing = true;
        previous.closed = true;
        previous.retire?.();
        void previous.peer?.close('replaced').catch(() => {});
        await fenceOwnedPeer(request.session, previous);
        if (ended || failed || scope.signal.aborted || peers.get(request.session) !== previous)
          throw new NativeBridgeError('stale-operation');
      } finally { replacements.delete(request.session); }
    }
    const entry = { peer: null, closed: false, attempt: null, sealed: null, sourceOperation: null, generation: null,
      grantId: request.grantId, retire: scope.retire, emitResource: scope.emitResource, replacing: false, resources: false, inputClosed: false, controlReported: false };
    // Reserve before the first await; concurrent offers cannot create two peers.
    peers.set(request.session, entry);
    own(entry);
    const current = () => {
      if (ended || failed || entry.closed || scope.signal.aborted || peers.get(request.session) !== entry ||
          (entry.sourceOperation !== null && sourceFences.has(entry.sourceOperation)))
        throw new NativeBridgeError('stopped');
    };
    const native = operation => {
      current();
      return channel.peer({ ...operation, session: request.session, ...(entry.attempt ? { attempt: entry.attempt } : {}) }, scope.generation);
    };
    // A certificate observation can race the answer's signing RPC. It waits for
    // this attempt's seal, never a later attempt or a renderer-supplied promise.
    let resolveSeal, rejectSeal;
    entry.sealed = new Promise((resolve, reject) => { resolveSeal = resolve; rejectSeal = reject; });
    void entry.sealed.catch(() => {});
    try {
      let prepared;
      let bootstrapped = false;
      if (inputFences.has(request.session)) {
        // A stopped input grant cannot allocate another peer. Only native
        // verification of a current independent resource grant admits setup.
        try { await channel.resourceSession(request.session, request.grantId, scope.generation, scope.signal); }
        catch { throw new NativeBridgeError('stale-operation'); }
        bootstrapped = true; current();
      }
      const prepareDeadline = performance.now() + 110000;
      const authorityDeadline = performance.now() + 10000;
      for (;;) {
        try { prepared = await native({ action: 'prepare', grantId: request.grantId }); break; }
        catch (error) {
          current();
          if (error.code === 'binding-mismatch' && !bootstrapped && typeof channel.resourceSession === 'function') {
            await channel.resourceSession(request.session, request.grantId, scope.generation, scope.signal);
            bootstrapped = true; current(); continue;
          }
          if (!['grant-invalid', 'busy'].includes(error.code) || performance.now() >= prepareDeadline ||
              (error.code === 'grant-invalid' && performance.now() >= authorityDeadline)) throw error;
          await pause(25, undefined, { signal: scope.signal });
        }
      }
      entry.attempt = prepared.attempt; entry.sourceOperation = prepared.sourceOperation; entry.generation = prepared.generation; current();
      entry.resources = prepared.resources === true;
      entry.profile = prepared.profile;
      entry.resourceChannels = prepared.resourceChannels ?? [];
      if (entry.resources) scope.retainResources?.();
      entry.inputClosed = prepared.profile === 'resources' || inputFences.has(request.session);
      if (entry.inputClosed && prepared.profile !== 'resources') throw new NativeBridgeError('stale-operation');
      const iceConfiguration = await channel.peerIce(request.session, entry.attempt, scope.generation, scope.signal);
      current();
      const controlStatus = state => {
        if (!state.inputReady || entry.inputClosed || entry.controlReported) return;
        if (!scope.emit({ event: 'lifecycle', session: request.session, state: 'active', reason: null }))
          throw new NativeBridgeError('stale-operation');
        entry.controlReported = true; report('Remote control active');
      };
      const { createOwnedInputPeer } = require('./remote-input-peer.cjs');
      const imageOperation = async (action, text, signal = scope.signal) => {
        current();
        const result = await channel.resourceText(request.session, entry.attempt, { action, text }, scope.generation, signal);
        current();
        if (result.packet) await entry.peer.sendResource('clipboard', result.packet, { signal });
        return result;
      };
      if (prepared.resourceChannels?.includes('file')) {
        entry.fileLane = createFileLane({ session: request.session, signal: scope.signal, report,
          emit: event => scope.emitResource?.(event),
          native: (action, text, signal) => {
            current();
            return channel.resourceText(request.session, entry.attempt, { action, text }, scope.generation, signal);
          },
          send: (data, signal) => entry.peer.sendResource('file', data, { signal }) });
      }
      const peer = await createOwnedInputPeer({ enabled: true, session: request.session,
        helperTransport: prepared.helperTransport, inputProfile: prepared.profile, signal: scope.signal,
        iceConfiguration,
        resourceChannels: prepared.resourceChannels ?? [],
        onResource: async (lane, text) => {
          current();
          if (lane === 'file' && entry.fileLane) {
            if (canTransferFiles()) await entry.fileLane.receive(text).catch(() => report('File transfer operation refused'));
            return;
          }
          if (lane !== 'clipboard') throw new NativeBridgeError('transport-mismatch');
          if (typeof text !== 'string') {
            if (!canReceiveImages() || !entry.imageIncoming) return;
            const frame = Buffer.from(text.buffer, text.byteOffset, text.byteLength);
            if (frame.length < 5 || frame.length > 65540) throw new NativeBridgeError('invalid-message');
            const index = frame.readUInt32BE(0), payload = frame.subarray(4);
            try {
              for (let offset = 0; offset < payload.length; offset += 32768) {
                const end = Math.min(offset + 32768, payload.length);
                await imageOperation('image-chunk', JSON.stringify({ index, offset,
                  last: end === payload.length, data: payload.subarray(offset, end).toString('base64') }), entry.incomingImageCancel.signal);
              }
              if (entry.incomingImageProgress) {
                entry.incomingImageProgress.bytes += payload.length;
                if (index % 16 === 0) imageStatus(scope.emitResource, request.session, entry.incomingImageProgress, 'transferring');
              }
            } catch {
              entry.imageIncoming = false; report('Clipboard image transfer stopped');
            }
            return;
          }
          let packet;
          try { packet = JSON.parse(text); } catch {}
          const kind = packet?.kind;
          if (kind === 'clipboard-sync') {
            if (canSyncClipboard()) {
              try { await imageOperation('sync-peer', text); } catch { report('Peer clipboard sync could not be verified'); }
            }
            return;
          }
          if (entry.imageOutgoing && packet?.transfer === entry.imageOutgoing &&
              ['file-accept', 'file-reject', 'file-cancel', 'file-receipt'].includes(kind)) {
            const signal = entry.outgoingImageCancel.signal;
            try {
              const state = await channel.resourceText(request.session, entry.attempt,
                { action: 'image-peer', text }, scope.generation, signal);
              current();
              if (!state.accepted) {
                const verified = ['verified', 'saved'].includes(state.receipt);
                imageStatus(scope.emitResource, request.session, entry.outgoingImageProgress, verified ? 'complete' : 'cancelled');
                entry.imageOutgoing = null;
                entry.outgoingImageCancel = null;
                entry.outgoingImageProgress = null;
                report(verified ? 'Helper verified clipboard image' : 'Clipboard image transfer ended');
                return;
              }
              for (;;) {
                current();
                const next = await channel.resourceText(request.session, entry.attempt,
                  { action: 'image-next', text: packet.transfer }, scope.generation, signal);
                current();
                const frame = next.packet ?? Buffer.from(next.frame, 'base64');
                await entry.peer.sendResource('clipboard', frame, { signal });
                if (next.packet) {
                  imageStatus(scope.emitResource, request.session, entry.outgoingImageProgress, 'verifying');
                  break;
                }
                entry.outgoingImageProgress.bytes += frame.length - 4;
                if (frame.readUInt32BE(0) % 16 === 0)
                  imageStatus(scope.emitResource, request.session, entry.outgoingImageProgress, 'transferring');
              }
            } catch { report('Clipboard image transfer stopped'); }
            return;
          }
          if (['file-accept', 'file-reject', 'file-receipt'].includes(kind)) return;
          if (kind === 'clipboard-image' || kind === 'file-complete' || kind === 'file-cancel') {
            if (!canReceiveImages()) return;
            const action = { 'clipboard-image': 'image-offer', 'file-complete': 'image-finish', 'file-cancel': 'image-cancel' }[kind];
            if (Boolean(entry.imageIncoming) === (kind === 'clipboard-image')) return;
            try {
              const result = await imageOperation(action, text, entry.incomingImageCancel?.signal ?? scope.signal);
              if (kind === 'clipboard-image' && JSON.parse(result.packet).kind === 'file-accept') {
                entry.imageIncoming = JSON.parse(result.packet).transfer;
                entry.incomingImageCancel = new AbortController();
                entry.incomingImageProgress = { transfer: entry.imageIncoming, direction: 'to-host', bytes: 0, total: packet.size };
                imageStatus(scope.emitResource, request.session, entry.incomingImageProgress, 'transferring');
              } else {
                const receipt = kind === 'file-complete' && result.packet ? JSON.parse(result.packet).result : null;
                const state = ['verified', 'saved'].includes(receipt) ? 'complete' : receipt === 'rejected' ? 'rejected' :
                  receipt === 'integrity-failure' ? 'failed' : 'cancelled';
                imageStatus(scope.emitResource, request.session, entry.incomingImageProgress, state);
                entry.imageIncoming = null;
                entry.incomingImageCancel = null;
                entry.incomingImageProgress = null;
              }
            } catch {
              entry.imageIncoming = false; report('Clipboard image transfer stopped');
            }
            return;
          }
          try {
            const result = await channel.resourceText(request.session, entry.attempt, { action: 'receive', text }, scope.generation, scope.signal);
            current(); report('Clipboard text copied');
            scope.emitResource?.({ event: 'resource.status', session: request.session, transfer: result.transfer,
              kind: 'text', direction: 'to-host', state: 'complete', bytes: result.bytes, total: result.bytes, reason: null });
          } catch (error) {
            if (['consent-denied', 'grant-invalid', 'invalid-message', 'busy', 'cancelled'].includes(error.code)) {
              report(error.code === 'consent-denied' ? 'Clipboard text was discarded' : 'Clipboard operation could not be confirmed'); return;
            }
            report('Clipboard transport failed');
            throw error;
          }
        },
        onResourceSend: async (lane, text, _connectionSignal, requestSignal) => {
          current();
          if (lane === 'file' && canTransferFiles() && entry.fileLane) {
            await entry.fileLane.verify(text, requestSignal ?? scope.signal);
            current();
            return;
          }
          if (lane !== 'clipboard') throw new NativeBridgeError('transport-mismatch');
          const operation = typeof text === 'string' ? { action: 'verify-send', text } :
            { action: 'image-verify-frame', text: Buffer.from(text).toString('base64') };
          await channel.resourceText(request.session, entry.attempt, operation, scope.generation, requestSignal ?? scope.signal);
          current();
        },
        onObserved: async fingerprint => {
          await entry.sealed; current();
          let state = await native({ action: 'observed', fingerprint }); current();
          const deadline = performance.now() + 5000;
          while (!state.ready) {
            if (performance.now() >= deadline) throw new NativeBridgeError('timeout');
            await pause(25, undefined, { signal: scope.signal }); current();
            state = await native({ action: 'check' }); current();
          }
          controlStatus(state);
          if (prepared.profile === 'resources') report('Secure resource connection established');
          return true;
        },
        onCheck: async () => {
          const state = await native({ action: 'check' }); current();
          if (!state.ready) throw new NativeBridgeError('stopped');
          controlStatus(state);
          if (state.inputAllowed === false) {
            entry.peer?.fenceInput();
            const notify = !entry.inputClosed && entry.controlReported;
            entry.inputClosed = true;
            if (notify) {
              scope.emit({ event: 'lifecycle', session: request.session, state: 'suspended', reason: 'error' });
              report('Control revoked; resource connection remains available');
            }
          }
        },
        onPacket: async (text, _signal, ingressNs) => {
          current();
          if (entry.inputClosed || prepared.profile === 'resources') throw new NativeBridgeError('stopped');
          if (!entry.controlReported) return; // Early gestures are discarded, never replayed after READY.
          await native({ action: 'packet', text, ingressNs }); current();
        },
        onCandidate: value => {
          current();
          if (!scope.emit({ event: 'peer.candidate', session: request.session, ...value }))
            throw new NativeBridgeError('stale-operation');
        },
        onClosed: async reason => {
          entry.closed = true; rejectSeal(new NativeBridgeError('stopped'));
          entry.incomingImageCancel?.abort();
          entry.outgoingImageCancel?.abort();
          for (const id of entry.sync?.keys() ?? []) endSync(entry, id);
          const wasCurrent = peers.get(request.session) === entry && !entry.replacing && !ended;
          if (wasCurrent && prepared.profile !== 'resources' && !entry.inputClosed) {
            report('Control revoked; cleanup pending');
            try { scope.emit({ event: 'lifecycle', session: request.session, state: 'suspended', reason: 'error' }); } catch {}
          }
          if (wasCurrent && entry.fileLane && canTransferFiles() && reason === 'authenticated-network-loss') {
            const publish = entry.fileLane.prepareInterruption();
            if (!entry.inputClosed) void fenceInput(request.session);
            try {
              const result = await channel.resourceText(request.session, entry.attempt, { action: 'file-interrupt', text: request.session },
                scope.generation, AbortSignal.any([scope.signal, AbortSignal.timeout(500)]));
              publish(result.transfers);
            } catch { publish([]); }
          }
          if (entry.resources) {
            scope.retire?.();
            if (wasCurrent) report('Resource connection closed');
          }
          return fenceOwnedPeer(request.session, entry);
        },
      });
      entry.peer = peer;
      current();
      const answer = await peer.offer(request.sdp);
      current();
      const signed = await native({ action: 'seal', ownFingerprint: answer.fingerprint });
      current(); resolveSeal();
      return { sdp: answer.sdp, transportSignature: signed.transportSignature };
    } catch (error) {
      entry.closed = true; rejectSeal(error);
      void entry.peer?.close('stopped').catch(() => {});
      await fenceOwnedPeer(request.session, entry);
      throw error;
    }
  }
  function stopAll() {
    ended = true;
    // Destroy the app-owned media path before awaiting native retained cleanup.
    stopMedia();
    if (!closing) {
      report('Cleanup pending');
      closing = opening.then(channel => channel.close());
      void closing.catch(() => { failed = true; report('Cleanup failed'); });
    }
    return closing;
  }
  async function dispatch(request, scope) {
    if (ended || failed || scope.signal.aborted) throw new NativeBridgeError('stopped');
    if (document === null) document = scope.generation;
    if (document !== scope.generation) { await stopAll(); throw new NativeBridgeError('stale-operation'); }
    const captureRequest = request.op.startsWith('capture.');
    const extensionRequest = request.p === 'palisade.assist.native.ext';
    const priorFence = inputFences.get(request.session);
    let ownedPeer = request.op === 'peer.candidate' ? peers.get(request.session) : null;
    let explicitFence;
    const cancel = () => {
      if (extensionRequest && request.op !== 'ext.hello') {
        // A resource request owns its cancellation signal, not the input peer.
        return;
      }
      if (captureRequest) { void fenceSource(request.operation).catch(() => {}); }
      else if (request.op === 'grant.offer') { /* Native private sequence owns cancellation, including late ACK delivery. */ }
      else if (request.op === 'peer.offer' || request.op === 'peer.candidate') {
        const entry = ownedPeer;
        if (entry) { void entry.peer?.close('stopped').catch(() => {}); void fenceOwnedPeer(request.session, entry).catch(() => {}); }
      }
      else if (request.op === 'peer.close') { explicitFence ??= fenceInput(request.session); void explicitFence.catch(() => {}); }
      else { void stopAll().catch(() => {}); }
    };
    scope.signal.addEventListener('abort', cancel, { once: true });
    try {
      const channel = await opening;
      await configured;
      if (ended || failed || scope.signal.aborted) throw new NativeBridgeError('stopped');
      if (extensionRequest && canTransferFiles() && ['resource.offer-file', 'resource.offer-files', 'resource.drop-surface'].includes(request.op)) {
        const entry = peers.get(request.session);
        if (!entry?.peer || entry.closed || !entry.fileLane) throw new ExtBridgeError('not-active');
        try { return await entry.fileLane.offer(request.grantId, scope.signal, scope.emit,
          request.op === 'resource.drop-surface' ? 'drop' : request.op === 'resource.offer-files' ? 'multiple' : 'single'); }
        catch (error) { throw new ExtBridgeError(EXT_ERRORS.includes(error.code) ? error.code : 'internal'); }
      }
      if (extensionRequest && canTransferFiles() && request.op === 'resource.resume') {
        const entry = peers.get(request.session);
        if (!entry?.peer || entry.closed || !entry.fileLane) throw new ExtBridgeError('not-active');
        try { return await entry.fileLane.resume(request.transfer, scope.signal, scope.emit); }
        catch (error) { throw new ExtBridgeError(EXT_ERRORS.includes(error.code) ? error.code : 'internal'); }
      }
      if (extensionRequest && request.op === 'resource.cancel' && canTransferFiles()) {
        const entry = peers.get(request.session);
        if (entry?.fileLane?.owns(request.transfer)) {
          const cancelled = entry.fileLane.cancel(request.transfer, scope.signal);
          await channel.extension(request, scope.generation).catch(() => {});
          await cancelled;
          return {};
        }
      }
      if (extensionRequest && request.op === 'resource.cancel' && canReceiveImages()) {
        const entry = peers.get(request.session);
        if (entry?.peer && !entry.closed && (entry.imageIncoming === request.transfer || entry.imageOutgoing === request.transfer)) {
          const progress = entry.imageIncoming === request.transfer ? entry.incomingImageProgress : entry.outgoingImageProgress;
          if (entry.imageIncoming === request.transfer) {
            entry.incomingImageCancel?.abort(); entry.incomingImageCancel = null; entry.imageIncoming = null;
          } else {
            entry.outgoingImageCancel?.abort(); entry.outgoingImageCancel = null; entry.imageOutgoing = null;
          }
          try {
            const result = await channel.resourceText(request.session, entry.attempt,
              { action: 'image-local-cancel', text: request.transfer }, scope.generation, scope.signal);
            await entry.peer.sendResource('clipboard', result.packet, { signal: scope.signal });
            imageStatus(scope.emit, request.session, progress, 'cancelled');
            return {};
          } catch (error) { throw new ExtBridgeError(EXT_ERRORS.includes(error.code) ? error.code : 'internal'); }
        }
      }
      if (extensionRequest && request.op === 'resource.sync' && canSyncClipboard()) {
        const entry = peers.get(request.session);
        if (!entry?.peer || entry.closed || !entry.resourceChannels?.includes('clipboard')) throw new ExtBridgeError('not-active');
        const publish = (capability, state, reason = null) => scope.emit({ event: 'sync.status',
          session: request.session, capability, state, reason });
        const native = (action, signal = scope.signal) => channel.resourceText(request.session, entry.attempt,
          { action, text: request.grantId }, scope.generation, signal);
        try {
          if (request.state === 'off') {
            const sync = endSync(entry, request.grantId);
            await channel.extension(request, scope.generation);
            if (sync?.capability) publish(sync.capability, 'off', 'local-stop');
            if (sync?.capability === 'clipboard_to_guest') {
              try {
                const off = await native('sync-off-packet');
                if (off.packet) await entry.peer.sendResource('clipboard', off.packet, { signal: scope.signal });
              } catch { report('Clipboard sync stopped locally. Helper notification was unavailable.'); }
            }
            return {};
          }
          entry.sync ??= new Map();
          if (entry.sync.has(request.grantId)) throw new ExtBridgeError('busy');
          const sync = { cancel: new AbortController(), capability: null, timer: null };
          entry.sync.set(request.grantId, sync);
          try {
            const result = await native('sync-on', AbortSignal.any([scope.signal, sync.cancel.signal]));
            if (entry.closed || sync.cancel.signal.aborted) throw new ExtBridgeError('cancelled');
            sync.capability = result.capability;
            if (sync.capability === 'clipboard_to_guest') {
              let pending = false;
              const poll = async () => {
                if (pending || sync.cancel.signal.aborted || entry.closed) return;
                pending = true;
                try {
                  const next = await native('sync-poll', sync.cancel.signal);
                  if (next.packet && !sync.cancel.signal.aborted && !entry.closed)
                    await entry.peer.sendResource('clipboard', next.packet, { signal: sync.cancel.signal });
                } catch {
                  if (!sync.cancel.signal.aborted) {
                    endSync(entry, request.grantId);
                    void channel.extension({ ...request, state: 'off' }, scope.generation).catch(() => {});
                    entry.emitResource?.({ event: 'sync.status', session: request.session,
                      capability: sync.capability, state: 'off', reason: 'error' });
                  }
                } finally { pending = false; }
              };
              sync.timer = setInterval(() => { void poll(); }, 1000);
              sync.timer.unref?.();
              void poll();
            }
            publish(sync.capability, 'on');
            return {};
          } catch (error) {
            endSync(entry, request.grantId);
            void channel.extension({ ...request, state: 'off' }, scope.generation).catch(() => {});
            throw error;
          }
        } catch (error) { throw new ExtBridgeError(EXT_ERRORS.includes(error.code) ? error.code : 'internal'); }
      }
      if (extensionRequest && request.op === 'resource.send-image' && canReceiveImages()) {
        const entry = peers.get(request.session);
        if (!entry?.peer || entry.closed || !entry.resourceChannels?.includes('clipboard')) throw new ExtBridgeError('not-active');
        try {
          const result = await channel.resourceText(request.session, entry.attempt,
            { action: 'image-send', text: request.grantId }, scope.generation, scope.signal);
          if (ended || entry.closed || scope.signal.aborted || peers.get(request.session) !== entry)
            throw new ExtBridgeError('cancelled');
          entry.imageOutgoing = result.transfer;
          entry.outgoingImageCancel = new AbortController();
          entry.outgoingImageProgress = { transfer: result.transfer, direction: 'to-guest', bytes: 0, total: JSON.parse(result.packet).size };
          try {
            await entry.peer.sendResource('clipboard', result.packet, { signal: scope.signal });
          } catch (error) {
            entry.outgoingImageCancel?.abort();
            entry.outgoingImageCancel = null;
            entry.imageOutgoing = null;
            entry.outgoingImageProgress = null;
            await channel.resourceText(request.session, entry.attempt,
              { action: 'image-local-cancel', text: result.transfer }, scope.generation).catch(() => {});
            throw error;
          }
          imageStatus(scope.emit, request.session, entry.outgoingImageProgress, 'offered');
          report('Clipboard image offered'); return { transfer: result.transfer };
        } catch (error) { throw new ExtBridgeError(EXT_ERRORS.includes(error.code) ? error.code : 'internal'); }
      }
      if (extensionRequest && request.op === 'resource.send-text') {
        const entry = peers.get(request.session);
        if (!entry?.peer || entry.closed || !entry.resourceChannels?.includes('clipboard')) throw new ExtBridgeError('not-active');
        try {
          const result = await channel.resourceText(request.session, entry.attempt,
            { action: 'send', version: request.v, grantId: request.grantId }, scope.generation, scope.signal);
          if (ended || failed || scope.signal.aborted || entry.closed || peers.get(request.session) !== entry) throw new ExtBridgeError('cancelled');
          await entry.peer.sendResource('clipboard', result.packet, { signal: scope.signal });
          if (scope.signal.aborted || ended || entry.closed) throw new ExtBridgeError('cancelled');
          scope.emit({ event: 'resource.status', session: request.session, transfer: result.transfer,
            kind: 'text', direction: 'to-guest', state: 'complete', bytes: result.bytes, total: result.bytes, reason: null,
            ...(request.v >= 2 ? { resumable: false } : {}) });
          report('Clipboard text queued on the secure channel'); return { transfer: result.transfer };
        } catch (error) { throw new ExtBridgeError(EXT_ERRORS.includes(error.code) ? error.code : 'internal'); }
      }
      if (extensionRequest) {
        const result = await channel.extension(request, scope.generation);
        if (request.op === 'ext.hello' && !scope.signal.aborted && !ended) {
          extendedClipboard = result.version >= 2 ? result.features : null;
          if (!canTransferFiles()) for (const entry of peers.values()) entry.fileLane?.close();
          if (!canSyncClipboard()) {
            for (const entry of peers.values()) {
              for (const id of entry.sync?.keys() ?? []) endSync(entry, id);
            }
          }
        }
        return result;
      }
      if (request.op === 'grant.offer') {
        let offered;
        try { offered = JSON.parse(request.grant)?.grant; } catch {}
        if (['control_mouse', 'control_keyboard'].includes(offered?.capability)) {
          const old = peers.get(request.session);
          if (old) {
            // Classification is issuer-verified native state, never raw JSON.
            let classification;
            const deadline = performance.now() + 10000;
            for (;;) {
              try { classification = await channel.peer({ action: 'inspect', session: request.session, grant: request.grant }, scope.generation); break; }
              catch (error) {
                if (scope.signal.aborted || ended || error.code !== 'grant-invalid' || performance.now() >= deadline) throw error;
                await pause(25, undefined, { signal: scope.signal });
              }
            }
            if (scope.signal.aborted || ended) throw new NativeBridgeError('stopped');
            if (classification.disposition === 'replacement' && peers.get(request.session) === old) {
              old.replacing = true; old.closed = true; old.retire?.();
              void old.peer?.close('replaced').catch(() => {});
              await fenceOwnedPeer(request.session, old);
            }
          }
          if (ended || failed || scope.signal.aborted) throw new NativeBridgeError('stopped');
        }
      }
      if (request.op === 'enroll.key') report('Awaiting local trust confirmation');
      if (request.op === 'enroll.prove') report('Awaiting native consent');
      if (request.op === 'peer.close') { explicitFence ??= fenceInput(request.session); await explicitFence; return {}; }
      if (request.op === 'peer.offer')
        return await offerPeer(channel, request, scope, entry => { ownedPeer = entry; });
      if (request.op === 'peer.candidate') {
        const entry = ownedPeer;
        if (!entry?.peer || entry.closed || (inputFences.has(request.session) && !entry.resources)) throw new NativeBridgeError('stale-operation');
        await channel.peer({ action: 'check', session: request.session, attempt: entry.attempt }, scope.generation);
        if (ended || entry.closed || scope.signal.aborted || peers.get(request.session) !== entry)
          throw new NativeBridgeError('stopped');
        await entry.peer.candidate(request.candidate, request.mid);
        return {};
      }
      if (captureRequest && publication) {
        if (request.op === 'capture.start') {
          if (sourceFences.has(request.operation)) throw new NativeBridgeError('stale-operation');
          await channel.request(request, scope.generation);
          if (scope.signal.aborted) throw new NativeBridgeError('cancelled');
          try { return await publication.dispatch(request, scope); }
          catch (error) { await fenceSource(request.operation); throw error; }
        }
        if (request.op === 'capture.bind') {
          try {
            const capture = publication.current();
            if (capture?.operation !== request.operation || capture.trackSid !== null ||
                !await channel.captureHealth(request.operation, scope.generation))
              throw new NativeBridgeError('stale-operation');
            await channel.request(request, scope.generation);
            return await publication.dispatch(request, scope);
          } catch (error) {
            if (publication.isCurrent(request.operation)) await publication.stop('source-lost');
            else await fenceSource(request.operation);
            throw error;
          }
        }
        if (!publication.isCurrent(request.operation)) await fenceSource(request.operation);
        return publication.dispatch(request, scope);
      }
      const result = await channel.request(request, scope.generation, request.op === 'grant.offer' ? scope.signal : undefined);
      if (ended || scope.signal.aborted) throw new NativeBridgeError('stopped');
      if (request.op === 'grant.offer') {
        let grant;
        try { grant = JSON.parse(request.grant)?.grant; } catch {}
        if (['control_mouse', 'control_keyboard'].includes(grant?.capability)) {
          const state = await channel.peer({ action: 'grant-state', session: request.session, grantId: grant.grantId }, scope.generation);
          if (ended || scope.signal.aborted || inputFences.get(request.session) !== priorFence) throw new NativeBridgeError('stopped');
          const old = peers.get(request.session);
          if (old && (old.generation !== state.generation || old.profile === 'resources')) {
            old.replacing = true; old.closed = true; old.retire?.();
            void old.peer?.close('replaced').catch(() => {});
            await fenceOwnedPeer(request.session, old);
          }
          if (priorFence) inputFences.delete(request.session);
        }
      }
      if (request.op === 'enroll.prove') report('Local enrollment confirmed; awaiting service verification');
      return result;
    } catch (error) {
      if (error.code === 'consent-denied') report('Consent denied');
      throw error;
    } finally { scope.signal.removeEventListener('abort', cancel); }
  }
  return Object.freeze({ dispatch, stopAll,
    stopCapture: async (reason = 'local-stop') => publication?.stop(reason),
    captureActive: () => Boolean(publication?.status().operation), ready: configured.then(() => undefined) });
}
module.exports = { createNativeRuntime };
