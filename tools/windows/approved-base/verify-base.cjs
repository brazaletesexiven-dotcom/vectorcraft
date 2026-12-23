// Build tooling only. Does not launch the app, submit jobs or read printer settings.
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const root = path.resolve(__dirname, '../../..');
const base = JSON.parse(fs.readFileSync(path.join(root, 'docs/baselines/v0.27.0-riso-approved-20261223.json'), 'utf8'));
const git = (...args) => execFileSync('git', ['-C', root, ...args], { encoding: 'utf8', windowsHide: true }).trim();
try {
  const sha = git('rev-parse', 'HEAD');
  git('merge-base', '--is-ancestor', base.application.commit, sha);
  if (git('status', '--porcelain')) throw Error('Commit or separately preserve pending changes before building.');
  const revision = process.env.VC_CANDIDATE_LIBRARY || base.shared.commit;
  if (!/^[0-9a-f]{40}$/.test(revision)) throw Error('Candidate library must be an immutable full SHA.');
  if (revision !== base.shared.commit) {
    const library = process.env.VC_LIBRARY_DIR || 'C:/proyectos/craft-libs-print-experimental';
    const libGit = (...args) => execFileSync('git', ['-C', library, ...args], { encoding: 'utf8', windowsHide: true }).trim();
    libGit('merge-base', '--is-ancestor', base.shared.commit, revision);
    if (libGit('rev-parse', 'HEAD') !== revision || libGit('status', '--porcelain')) throw Error('Candidate library checkout must be clean at the requested descendant commit.');
  }
  const repository = 'https://github.com/' + base.shared.repository;
  for (const file of ['Cargo.toml', 'apps/vectorcraft-web/Cargo.toml']) {
    const lines = fs.readFileSync(path.join(root, file), 'utf8').split(/\r?\n/).filter(s => /git\s*=.*craft-libs/.test(s));
    if (!lines.length || lines.some(s => !s.includes('"' + repository + '"') || !s.includes('"' + revision + '"'))) {
      throw Error('Inconsistent approved craft-libs dependency: ' + file);
    }
  }
  const lock = fs.readFileSync(path.join(root, 'Cargo.lock'), 'utf8');
  const sources = lock.split(/\r?\n/).filter(s => /^source = .*craft-libs/.test(s));
  if (!sources.length || sources.some(s => !s.includes(repository + '?rev=' + revision + '#' + revision))) {
    throw Error('Cargo.lock does not preserve the approved shared revision.');
  }
  const fonts = process.env.CRAFT_FONTS_DIR || 'C:/proyectos/craft-fonts-v027';
  const fontSha = execFileSync('git', ['-C', fonts, 'rev-parse', 'HEAD'], { encoding: 'utf8', windowsHide: true }).trim();
  if (fontSha !== base.fonts.commit) throw Error('Font revision differs from the approved base.');
  if (execFileSync('git', ['-C', fonts, 'status', '--porcelain'], { encoding: 'utf8', windowsHide: true }).trim()) throw Error('The font checkout has pending changes.');
  if (process.env.VC_IDENTITY_FILE) {
    fs.writeFileSync(process.env.VC_IDENTITY_FILE, 'set "VECTORCRAFT_BUILD_SHA=' + sha + '"\r\n');
  }
  console.log(JSON.stringify({ source: sha, shared: revision, fonts: fontSha, baseline: base.id }));
} catch (error) {
  console.error('Build refused: ' + error.message);
  process.exitCode = 1;
}
