// Builds the background helper and puts it where Tauri looks for programs to
// ship next to the launcher (see "externalBin" in tauri.conf.json).
import { execFileSync } from 'node:child_process';
import { closeSync, copyFileSync, existsSync, mkdirSync, openSync, readSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const target = join(root, 'target');
const binaries = join(root, 'src-tauri', 'binaries');
const cargo = (...args) => execFileSync('cargo', args, { cwd: root, stdio: 'inherit' });

/** Every Windows program starts with the letters MZ. */
function isProgram(file) {
  const start = Buffer.alloc(2);
  const handle = openSync(file, 'r');
  try {
    readSync(handle, start, 0, 2, 0);
  } finally {
    closeSync(handle);
  }
  return start.toString('latin1') === 'MZ';
}

// The helper keeps running after Atelier's window closes, and Windows doesn't
// let anyone replace a running program. Only copies started from this folder
// are asked to stop: the installed one is somewhere else.
for (const [folder, development] of [
  ['debug', '1'],
  ['release', ''],
]) {
  const file = join(target, folder, 'atelier-helper.exe');
  if (!existsSync(file) || !isProgram(file)) continue;
  try {
    closeSync(openSync(file, 'r+'));
  } catch {
    const env = { ...process.env };
    if (development) env.ATELIER_DEV = development;
    execFileSync(file, ['--stop'], { env, stdio: 'inherit' });
  }
}

// If the PC loses power right after a build, Windows can leave an empty file
// behind. Cargo only compares dates, so it would keep using it, and Windows
// would refuse to run it ("not a valid Win32 application", error 193).
for (const [profile, folder] of [
  ['dev', 'debug'],
  ['release', 'release'],
]) {
  for (const name of ['atelier', 'atelier-helper']) {
    const file = join(target, folder, `${name}.exe`);
    if (existsSync(file) && !isProgram(file)) {
      console.log(`${file} is damaged, building it again.`);
      cargo('clean', '--package', name, '--profile', profile);
    }
  }
}

cargo('build', '--release', '--package', 'atelier-helper');
mkdirSync(binaries, { recursive: true });
copyFileSync(
  join(target, 'release', 'atelier-helper.exe'),
  join(binaries, 'atelier-helper-x86_64-pc-windows-msvc.exe'),
);
