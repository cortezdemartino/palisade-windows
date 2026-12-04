'use strict';
// Dormant successor contract. No production imports, IPC handlers, or delivery.
const PROTOCOL = 'palisade.assist.control.immediate';
const FEATURE = 'immediateLocalYield';
const { inputPacket } = require('./remote-input-policy.cjs');
const fields = new Map([
  ['status', ['state']], ['barrier', []], ['input', ['packet']],
]);
const states = new Set(['yielded', 'ready', 'barrier-accepted', 'cleanup-pending', 'stopped', 'unavailable']);
const token = value => typeof value === 'string' && /^[A-Za-z0-9_-]{8,128}$/.test(value);
const integer = (value, max) => Number.isSafeInteger(value) && value >= 0 && value <= max;
const exact = (value, keys) => value && typeof value === 'object' && !Array.isArray(value) &&
  Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key));

function negotiate(offered, selected, features, qualified) {
  if (!Array.isArray(offered) || offered.length < 1 || offered.length > 8 ||
      offered.some(version => !integer(version, 255) || version === 0) ||
      new Set(offered).size !== offered.length || ![1, 2, 3, 4].includes(selected) ||
      !offered.includes(selected) || !Array.isArray(features) || features.length > 32 ||
      features.some(feature => typeof feature !== 'string' || !/^[A-Za-z][A-Za-z0-9]{0,63}$/.test(feature)) ||
      new Set(features).size !== features.length) throw Error('unsupported');
  if (features.includes(FEATURE) && (selected !== 4 || qualified !== true)) throw Error('unsupported');
  return selected === 4 && qualified === true && features.includes(FEATURE);
}

function parse(raw) {
  if (typeof raw !== 'string' || Buffer.byteLength(raw) > 20000) throw Error('invalid-message');
  let m;
  try { m = JSON.parse(raw); } catch { throw Error('invalid-message'); }
  const extra = fields.get(m?.kind);
  if (!extra || JSON.stringify(m) !== raw || !exact(m, ['p', 'v', 'kind', 'session', 'peer', 'grant', 'gen', 'epoch', 'seq', ...extra]) ||
      m.p !== PROTOCOL || m.v !== 1 || ![m.session, m.peer, m.grant].every(token) ||
      !integer(m.gen, Number.MAX_SAFE_INTEGER) || m.gen === 0 || !integer(m.epoch, 0x7fffffff) ||
      !integer(m.seq, 0xffffffff) || (m.kind === 'status' && !states.has(m.state)) ||
      (m.kind === 'input' && (typeof m.packet !== 'string' || !m.packet || Buffer.byteLength(m.packet) > 16384)))
    throw Error('invalid-message');
  if (m.kind === 'input') {
    inputPacket(m.packet, m.session, 'input2');
    const packet = JSON.parse(m.packet);
    if (JSON.stringify(packet) !== m.packet || packet.p !== 'palisade.assist.control' ||
        packet.v !== 2 || packet.grant !== m.grant || packet.gen !== m.gen || packet.seq !== m.seq)
      throw Error('binding-mismatch');
  }
  return Object.freeze(m);
}

// Reference endpoint, one carried grant. The embedding test supplies transport
// provenance. This model cannot establish physical readiness or grant authority.
function simulate(binding) {
  let epoch = -1, nativeSequence = -1, helperSequence = -1;
  let state = 'unavailable', acknowledged = false, terminal = false;
  return (raw, origin) => {
    const m = parse(raw);
    if (!['native', 'helper'].includes(origin) || (m.kind === 'status') !== (origin === 'native') ||
        !['session', 'peer', 'grant', 'gen'].every(key => m[key] === binding[key])) throw Error('binding-mismatch');
    if (terminal) throw Error('revoked');
    if (origin === 'native') {
      if (m.seq <= nativeSequence) throw Error('replay');
      if (m.epoch < epoch) throw Error('stale-epoch');
      if (m.state === 'barrier-accepted' && (m.epoch !== epoch || state !== 'ready' || !acknowledged))
        throw Error('stale-epoch');
      if (m.state === 'ready' && m.epoch === epoch && !['yielded', 'cleanup-pending', 'unavailable'].includes(state))
        throw Error('stale-epoch');
      if (m.epoch !== epoch || m.state !== 'barrier-accepted') acknowledged = false;
      epoch = m.epoch; nativeSequence = m.seq; state = m.state;
      terminal = state === 'stopped' || state === 'unavailable';
      return state;
    }
    if (m.seq <= helperSequence) throw Error('replay');
    helperSequence = m.seq;
    if (m.epoch !== epoch) throw Error('stale-epoch');
    if (m.kind === 'barrier' && state === 'ready' && !acknowledged) {
      acknowledged = true;
      return 'barrier-received';
    }
    if (m.kind !== 'input' || state !== 'barrier-accepted') throw Error('yielded');
    return 'simulated-admission';
  };
}
module.exports = { PROTOCOL, FEATURE, negotiate, parse, simulate };
