const fs = require('node:fs/promises');
const path = require('node:path');
const { createReadStream } = require('node:fs');
const { createHash } = require('node:crypto');
const { execFileSync } = require('node:child_process');
const root = path.resolve(__dirname, '../../..');
const target = process.env.CARGO_TARGET_DIR || 'C:/proyectos/vectorcraft-local-build';
const cargoProfile = process.env.VC_BUILD_PROFILE || 'release';
if (!['release', 'quick'].includes(cargoProfile)) throw Error('Unsupported build profile.');
(async () => {
  const sha = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8', windowsHide: true }).trim();
  if (sha !== process.env.VECTORCRAFT_BUILD_SHA) throw Error('Source changed during the build.');
  if (execFileSync('git', ['-C', root, 'status', '--porcelain'], { encoding: 'utf8', windowsHide: true }).trim()) throw Error('Source changed during the build.');
  const executables = {};
  for (const name of ['vectorcraft.exe', 'vectorcraft-cli.exe']) {
    const h = createHash('sha256');
    for await (const bytes of createReadStream(path.join(target, 'x86_64-pc-windows-msvc/' + cargoProfile, name))) h.update(bytes);
    executables[name] = h.digest('hex');
  }
  const base = JSON.parse(await fs.readFile(path.join(root, 'docs/baselines/v0.27.0-riso-approved-20261223.json'), 'utf8'));
  const receipt = { source: sha, shared: process.env.VC_CANDIDATE_LIBRARY || base.shared.commit, fonts: base.fonts.commit, builtAt: new Date().toISOString(), executables, cargoProfile, profile: cargoProfile + '; debug=0; static CRT' , tests: 'Build only; run regressions separately before promotion.' };
  await fs.writeFile(path.join(target, 'approved-build-receipt.json'), JSON.stringify(receipt, null, 2) + '\n');
  console.log('Build receipt saved.');
})().catch(error => { console.error(error.message); process.exitCode = 1; });
