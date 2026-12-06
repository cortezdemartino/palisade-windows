'use strict';
const { spawnSync } = require('node:child_process');
const { performance } = require('node:perf_hooks');
const path = require('node:path'),
  fs = require('node:fs/promises');
const { flipFuses, getCurrentFuseWire, FuseVersion, FuseV1Options } = require('@electron/fuses');
const { unlocked } = require('./fixture-image-lock.cjs');
async function main() {
  await require('./build-assist-preload.cjs').buildAssistPreload();
  const root = path.resolve(__dirname, '..'),
    binary = require('electron'),
    fuse = FuseV1Options.GrantFileProtocolExtraPrivileges,
    original = await unlocked(() => getCurrentFuseWire(binary));
  try {
    await unlocked(() => flipFuses(binary, { version: FuseVersion.V1, [fuse]: false }));
    const env = { ...process.env };
    delete env.ELECTRON_RUN_AS_NODE;
    const cases = [
      ['assist-dom-stream-smoke.cjs', [], 'assist-dom-stream-result.json'],
      ['assist-local-video-smoke.cjs', [], 'assist-local-video-result.json'],
      ['assist-local-video-negative.cjs', [], 'assist-local-video-negative-result.json'],
      ['assist-local-video-smoke.cjs', ['--owned-window'], 'assist-owned-window-result.json'],
      ['assist-local-video-smoke.cjs', ['--native-publication'], 'assist-native-capture-result.json'],
    ];
    for (const [file, args, result] of cases) {
      const output = path.join(root, 'out', result);
      await fs.rm(output, { force: true });
      const started = performance.now();
      const run = spawnSync(binary, [path.join(__dirname, file), ...args], {
        cwd: root,
        env,
        windowsHide: true,
        stdio: 'inherit',
        timeout: 100000,
        shell: false,
      });
      if (run.error || run.status !== 0) throw Error(file + ' failed');
      const evidence = JSON.parse(await fs.readFile(output, 'utf8'));
      if (evidence.passed !== true || evidence.electron !== '44.7.2')
        throw Error('Missing exact-runtime capture evidence');
      console.log('Capture fixture', args[0] || result, Math.round(performance.now() - started), 'ms');
    }
    console.log(
      'Isolated capture component fixtures passed with release file-protocol restrictions.',
    );
  } finally {
    await unlocked(() => flipFuses(binary, { version: FuseVersion.V1, [fuse]: original[fuse] === 49 }), binary);
  }
}
main().catch((error) => {
  console.error(error.message);
  process.exitCode = 1;
});
