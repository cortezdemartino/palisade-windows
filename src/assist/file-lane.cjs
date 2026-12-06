'use strict';
const { Buffer } = require('node:buffer');
const { performance } = require('node:perf_hooks');

const FILE_CHUNK = 32768;

function createFileLane({ session, native, send, emit, report, signal }) {
  let incoming = null;
  let outgoing = null;
  let selecting = false;
  let selectingFile = null;
  const queue = [];

  function update(file, state, reason = null, resumable = false) {
    if (state === 'transferring') {
      const now = performance.now();
      const elapsed = now - file.sample.at;
      if (elapsed >= 1000) {
        const rate = Math.round(Math.max(0, file.bytes - file.sample.bytes) * 1000 / elapsed / 1024);
        report(`File ${file.direction === 'to-host' ? 'receiving' : 'sending'} · ${String(rate)} KiB/s`);
        file.sample = { at: now, bytes: file.bytes };
      }
    }
    emit({ event: 'resource.status', session, transfer: file.transfer, kind: 'file',
      direction: file.direction, state, reason, bytes: file.bytes, total: file.total, resumable });
  }
  function transfer(offer, direction) {
    return { transfer: offer.transfer, direction, total: offer.size, bytes: 0, controller: new AbortController(), sample: { at: performance.now(), bytes: 0 } };
  }
  function valid(file) {
    return AbortSignal.any([signal, file.controller.signal]);
  }
  function arm(file, milliseconds = 30000) {
    clearTimeout(file.timer);
    file.timer = setTimeout(async () => {
      await cancel(file, signal, 'failed', 'stalled');
    }, milliseconds);
    file.timer.unref?.();
  }
  function settle(file) {
    clearTimeout(file.timer);
    file.controller.abort();
    if (incoming === file) incoming = null;
    if (outgoing === file) outgoing = null;
  }
  function close() {
    queue.length = 0;
    selectingFile?.controller.abort();
    if (incoming) settle(incoming);
    if (outgoing) settle(outgoing);
  }
  signal.addEventListener('abort', close, { once: true });

  async function cancel(file, requestSignal = signal, state = 'cancelled', reason = 'local-stop') {
    if (file !== incoming && file !== outgoing) return;
    settle(file);
    update(file, state, reason);
    try {
      const result = await native('file-cancel', file.transfer, requestSignal);
      if (result.packet) await send(result.packet, requestSignal);
    } catch { report('File transfer stopped'); }
    finally { void pump(); }
  }
  async function stream(file) {
    const operationSignal = valid(file);
    try {
      update(file, 'transferring');
      while (!operationSignal.aborted) {
        const result = await native('file-next', file.transfer, operationSignal);
        if (result.packet) {
          await send(result.packet, operationSignal);
          arm(file);
          update(file, 'verifying');
          return;
        }
        const frame = Buffer.from(result.frame, 'base64');
        try {
          await send(frame, operationSignal);
          file.bytes += frame.length - 4;
          arm(file);
          if (frame.readUInt32BE(0) % 16 === 0 || file.bytes === file.total) update(file, 'transferring');
        } finally { frame.fill(0); }
      }
    } catch {
      if (!operationSignal.aborted) {
        report('File transport failed');
        await cancel(file, signal, 'failed', 'error');
      }
    }
  }
  async function sendOffer(result, requestSignal, publish) {
    const file = transfer(JSON.parse(result.packet), 'to-guest');
    outgoing = file;
    try {
      await send(result.packet, AbortSignal.any([valid(file), requestSignal]));
    } catch (error) {
      await cancel(file, signal, 'failed', 'error');
    }
    arm(file);
    publish({ event: 'resource.status', session, transfer: file.transfer, kind: 'file',
      direction: file.direction, state: 'offered', reason: null, bytes: 0, total: file.total, resumable: false });
    return { transfer: result.transfer };
  }
  async function pump() {
    if (outgoing || selecting || signal.aborted) return;
    selecting = true;
    try {
      while (queue.length && !outgoing && !signal.aborted) {
        const item = queue.shift();
        selectingFile = item;
        try {
          const requestSignal = AbortSignal.any([signal, item.controller.signal]);
          update(item, 'awaiting-local-confirmation');
          const result = await native('file-dequeue', item.transfer, requestSignal);
          await sendOffer(result, requestSignal, emit);
        } catch {
          update(item, item.controller.signal.aborted ? 'cancelled' : 'failed', 'error');
        } finally { selectingFile = null; }
      }
    } finally { selecting = false; }
  }
  return {
    close,
    prepareInterruption() {
      const files = [incoming, outgoing].filter(Boolean);
      for (const file of files) file.controller.abort();
      close();
      return retained => {
        for (const file of files) update(file, 'failed', 'stream-ended', retained.includes(file.transfer));
      };
    },
    async resume(previous, requestSignal, requestEmit) {
      if (outgoing || selecting || queue.length) throw Object.assign(Error('File transfer already pending'), { code: 'busy' });
      selecting = true;
      try {
        const operationSignal = AbortSignal.any([signal, requestSignal]);
        const result = await native('file-resume', previous, operationSignal);
        return await sendOffer(result, operationSignal, requestEmit);
      } finally { selecting = false; }
    },
    owns(id) { return [incoming, outgoing, selectingFile, ...queue].some(file => file?.transfer === id); },
    async cancel(id, requestSignal) {
      const file = [incoming, outgoing].find(candidate => candidate?.transfer === id);
      if (file) { await cancel(file, requestSignal); return; }
      const index = queue.findIndex(item => item.transfer === id);
      if (index >= 0) {
        const [item] = queue.splice(index, 1);
        await native('file-cancel', id, requestSignal).catch(() => {});
        update(item, 'cancelled', 'local-stop');
      } else if (selectingFile?.transfer === id) {
        selectingFile.controller.abort();
      }
    },
    async offer(grant, requestSignal, requestEmit, mode = 'single') {
      if (outgoing || selecting || queue.length) throw Object.assign(Error('File selection already pending'), { code: 'busy' });
      selecting = true;
      try {
        const operationSignal = AbortSignal.any([signal, requestSignal]);
        if (mode === 'single') {
          const result = await native('file-send', grant, operationSignal);
          return await sendOffer(result, operationSignal, requestEmit);
        }
        const { transfers } = await native(mode === 'drop' ? 'file-drop' : 'file-queue', grant, operationSignal);
        queue.push(...transfers.map(id => transfer({ transfer: id, size: 0 }, 'to-guest')));
        report(`${String(transfers.length)} files queued`);
        return mode === 'drop' ? {} : { transfers };
      } finally {
        selecting = false;
        if (queue.length) void pump();
      }
    },
    async receive(value) {
      if (typeof value !== 'string') {
        const file = incoming;
        if (!file) return;
        const frame = Buffer.from(value.buffer, value.byteOffset, value.byteLength);
        const index = frame.readUInt32BE(0);
        const payload = frame.subarray(4);
        try {
          for (let offset = 0; offset < payload.length; offset += FILE_CHUNK) {
            const end = Math.min(offset + FILE_CHUNK, payload.length);
            const result = await native('file-chunk', JSON.stringify({ index, offset, last: end === payload.length,
              data: payload.subarray(offset, end).toString('base64') }), valid(file));
            if (result.packet) {
              await send(result.packet, valid(file));
              throw Error('Native staging refused a chunk');
            }
          }
          file.bytes += payload.length;
          arm(file);
          if (index % 16 === 0 || file.bytes === file.total) update(file, 'transferring');
        } catch {
          if (!valid(file).aborted) {
            settle(file);
            report('File transport failed');
            update(file, 'failed', 'error');
          }
        } finally { frame.fill(0); }
        return;
      }
      let packet;
      try { packet = JSON.parse(value); } catch { return; }
      if (['file-offer', 'file-resume-offer'].includes(packet?.kind)) {
        const result = await native('file-peer', value, signal);
        if (result.state === 'receiving') {
          incoming = transfer(packet, 'to-host');
          incoming.bytes = result.offset ?? 0;
          incoming.sample.bytes = incoming.bytes;
          arm(incoming);
          update(incoming, 'transferring');
        }
        if (result.packet) await send(result.packet, signal);
        return;
      }
      const file = [incoming, outgoing].find(candidate => candidate?.transfer === packet?.transfer);
      if (!file) return;
      const operationSignal = valid(file);
      try {
        if (packet.kind === 'file-complete') {
          arm(file, 120000);
          update(file, 'verifying');
        }
        let result = await native('file-peer', value, operationSignal);
        if (result.packet) await send(result.packet, operationSignal);
        if (result.state === 'verified' && file.direction === 'to-host') {
          arm(file, 70000);
          update(file, 'awaiting-local-confirmation');
          result = await native('file-save', file.transfer, operationSignal);
          if (result.packet) await send(result.packet, operationSignal);
        }
        if (result.state === 'sending') {
          file.bytes = result.offset ?? 0;
          file.sample.bytes = file.bytes;
          void stream(file);
          return;
        }
        if (result.state === 'verified') {
          update(file, 'complete');
          report('Helper verified the file');
          settle(file);
          void pump();
          return;
        }
        const state = { saved: 'complete', rejected: 'rejected', cancelled: 'cancelled', 'integrity-failure': 'failed' }[result.state];
        if (state) {
          update(file, state, state === 'failed' ? 'integrity-failure' : null);
          if (result.state === 'saved') report(file.direction === 'to-host' ? 'File saved' : 'Helper saved the file');
          settle(file);
          void pump();
        }
      } catch {
        if (!operationSignal.aborted) report('File transfer operation refused');
      }
    },
    verify(value, requestSignal) {
      return typeof value === 'string' ? native('file-verify', value, requestSignal) :
        native('file-verify-frame', Buffer.from(value).toString('base64'), requestSignal);
    },
  };
}
module.exports = { createFileLane };
