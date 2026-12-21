// Writes THIRD-PARTY-LICENSES.txt: every library that ends up in Atelier, with
// its license text. Run it after changing dependencies: npm run licenses
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const root = join(import.meta.dirname, '..');
const cargo = (...args) => execFileSync('cargo', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });

const used = new Set(
  cargo('tree', '--workspace', '-e', 'normal', '--target', 'x86_64-pc-windows-msvc', '--prefix', 'none', '-f', '{p}', '--locked')
    .split('\n').map((line) => line.trim().split(' ').slice(0, 2).join(' ')).filter(Boolean),
);
const crates = JSON.parse(cargo('metadata', '--format-version', '1', '--locked')).packages
  .filter((p) => p.source && used.has(`${p.name} v${p.version}`))
  .map((p) => ({ name: p.name, version: p.version, license: p.license, link: p.repository, folder: dirname(p.manifest_path) }));

const modules = [];
const visit = (name) => {
  const folder = join(root, 'node_modules', name);
  if (modules.some((m) => m.name === name) || !existsSync(folder)) return;
  const p = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8'));
  modules.push({ name, version: p.version, license: p.license, link: typeof p.repository === 'string' ? p.repository : p.repository?.url, folder });
  Object.keys(p.dependencies ?? {}).forEach(visit);
};
Object.keys(JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')).dependencies).forEach(visit);

const own = [
  { name: 'Inter', version: '(font)', license: 'OFL-1.1', link: 'https://rsms.me/inter/', text: readFileSync(join(root, 'src/assets/fonts/OFL.txt'), 'utf8') },
  { name: 'Lucide', version: '(icons)', license: 'ISC', link: 'https://lucide.dev', text: readFileSync(join(root, 'src/icons/LUCIDE-LICENSE.txt'), 'utf8') },
];

// The same text is only printed once, with everything it covers.
const texts = new Map();
const without = [];
for (const item of [...own, ...modules, ...crates].sort((a, b) => a.name.localeCompare(b.name, 'en'))) {
  const found = item.text ? [item.text] : readdirSync(item.folder).filter((file) => /^(licen[cs]e|copying|notice|unlicense)/i.test(file)).sort()
    .flatMap((file) => { try { return [readFileSync(join(item.folder, file), 'utf8')]; } catch { return []; } });
  if (found.length === 0) without.push(item);
  for (const text of found) {
    const clean = text.replaceAll('\r\n', '\n').trim();
    const same = clean.replace(/\s+/g, ' ');
    if (!texts.has(same)) texts.set(same, { text: clean, items: [] });
    texts.get(same).items.push(item);
  }
}
const line = (item) => `${item.name} ${item.version} (${item.license})${item.link ? `, ${item.link.replace(/^git\+|\.git$/g, '')}` : ''}`;
const rule = '='.repeat(78);
const parts = [
  'Atelier is built with these libraries, a font and icons. Thank you to everyone\nwho made them. Their licenses follow.\n\nLibraries under the MPL-2.0 are used unchanged. Their source code is at the\naddresses below.',
  ...[...texts.values()].map(({ text, items }) => `${items.map(line).join('\n')}\n\n${text}`),
];
if (without.length > 0) parts.push(`These come without a license file. They use the licenses named here:\n\n${without.map(line).join('\n')}`);
writeFileSync(join(root, 'THIRD-PARTY-LICENSES.txt'), `${parts.join(`\n\n${rule}\n\n`)}\n`);
console.log(`${crates.length} crates, ${modules.length} npm packages, ${texts.size} different texts, ${without.length} without a file`);
