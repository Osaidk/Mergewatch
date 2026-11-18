'use strict';

// Runs the Tauri CLI or Cargo with Rust's build output kept outside the project folder.
// Rust builds write 1 to 3 GB of files. In a synced folder, such as OneDrive, those files would
// upload on every build, so they go to a local cache folder instead. Set CARGO_TARGET_DIR to
// choose a different folder.
//
//   node scripts/run.js tauri dev
//   node scripts/run.js tauri build    (also copies the installers into dist/)
//   node scripts/run.js cargo test

const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const [tool, ...args] = process.argv.slice(2);
if (!['tauri', 'cargo'].includes(tool)) {
  console.error('Usage: node scripts/run.js <tauri|cargo> [arguments]');
  process.exit(2);
}

const cacheRoot = process.platform === 'win32'
  ? process.env.LOCALAPPDATA || path.join(os.homedir(), 'AppData', 'Local')
  : process.platform === 'darwin'
    ? path.join(os.homedir(), 'Library', 'Caches')
    : process.env.XDG_CACHE_HOME || path.join(os.homedir(), '.cache');

const env = {
  ...process.env,
  CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR || path.join(cacheRoot, 'mergewatch', 'target')
};
// rustup installs Cargo here, and a shell opened before the install doesn't have it on PATH yet.
env.PATH = [path.join(os.homedir(), '.cargo', 'bin'), env.PATH || env.Path].join(path.delimiter);

const root = path.join(__dirname, '..');
// Cargo runs without a shell, so paths with spaces stay one argument.
const cargoExe = path.join(os.homedir(), '.cargo', 'bin', process.platform === 'win32' ? 'cargo.exe' : 'cargo');
const command = tool === 'tauri'
  ? { file: process.execPath, args: [require.resolve('@tauri-apps/cli/tauri.js'), ...args] }
  : { file: fs.existsSync(cargoExe) ? cargoExe : 'cargo', args: [...args, '--manifest-path', path.join(root, 'src-tauri', 'Cargo.toml')] };

console.log(`Rust build output: ${env.CARGO_TARGET_DIR}`);
const result = spawnSync(command.file, command.args, { cwd: root, env, stdio: 'inherit' });
if (result.error) console.error(result.error.message);

// After a build, copy the installers into dist/ in the project, so they're easy to find.
if (tool === 'tauri' && args[0] === 'build' && result.status === 0) {
  const bundle = path.join(env.CARGO_TARGET_DIR, 'release', 'bundle');
  const dist = path.join(root, 'dist');
  fs.mkdirSync(dist, { recursive: true });
  const wanted = /\.(exe|dmg|AppImage|deb)$/;
  for (const kind of fs.existsSync(bundle) ? fs.readdirSync(bundle) : []) {
    for (const name of fs.readdirSync(path.join(bundle, kind)).filter((n) => wanted.test(n))) {
      fs.copyFileSync(path.join(bundle, kind, name), path.join(dist, name));
      console.log(`Installer: ${path.join(dist, name)}`);
    }
  }
}
process.exit(result.status ?? 1);
