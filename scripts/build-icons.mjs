// Rebuilds every app icon: node scripts/build-icons.mjs
// macOS icons come from src-tauri/icons/macos/*.svg. Windows icons are drawn here, once per size,
// so the tiles land on whole pixels and stay sharp in the tray and on the taskbar.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const icons = join(root, 'src-tauri/icons');
const cli = join(root, 'frontend/node_modules/@tauri-apps/cli/tauri.js');
const tmp = mkdtempSync(join(tmpdir(), 'stackdock-icons-'));

// Pixel size -> [margin, tile, gap]; margin * 2 + tile * 2 + gap is the full width.
const GRID = { 16: [2, 5, 2], 20: [3, 6, 2], 24: [3, 8, 2], 32: [4, 11, 2], 40: [5, 14, 2], 48: [6, 16, 4] };

const gradient = (id, from, to) =>
  `<linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1"><stop ${from}/><stop offset="1" ${to}/></linearGradient>`;
const color = (hex, opacity = 1) => `stop-color="${hex}" stop-opacity="${opacity}"`;

function windowsIcon(size) {
  const unit = size / 256;
  const [margin, tile, gap] = GRID[size] ?? [40 * unit, 80 * unit, 16 * unit];
  const far = margin + tile + gap;
  const line = Math.max(1, 2 * unit);
  const rect = (x, y, width, radius, paint) =>
    `<rect x="${x}" y="${y}" width="${width}" height="${width}" rx="${radius}" ${paint}/>`;
  const box = (x, y, fill) => {
    const base = rect(x, y, tile, tile * 0.25, `fill="url(#${fill})"`);
    if (size < 48) return base;
    return base + rect(x + line / 2, y + line / 2, tile - line, tile * 0.25 - line / 2, `fill="none" stroke="url(#edge)" stroke-width="${line}"`);
  };
  const glow = `<circle cx="${far + tile / 2}" cy="${margin + tile / 2}" r="${tile * 1.05}" fill="url(#glow)"/>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}"><defs>
${gradient('body', color('#3a3e47'), color('#1a1c21'))}${gradient('rim', color('#fff', size < 48 ? 0.18 : 0.3), color('#fff', 0.08))}
${gradient('edge', color('#fff', 0.42), color('#fff', 0.04))}${gradient('white', color('#f7f8fa'), color('#cfd2d9'))}
${gradient('green', color('#5cf2ae'), color('#1cc983'))}${gradient('grey', color('#a0a5b0'), color('#747986'))}
${gradient('dark', color('#555a66'), color('#3d414b'))}
<radialGradient id="glow"><stop ${color('#34e39a', 0.5)}/><stop offset="1" ${color('#34e39a', 0)}/></radialGradient></defs>
${rect(0, 0, size, size * 0.22, 'fill="url(#body)"')}${size < 48 ? '' : glow}
${box(margin, margin, 'white')}${box(far, margin, 'green')}${box(margin, far, 'grey')}${box(far, far, 'dark')}
${rect(line / 2, line / 2, size - line, size * 0.22 - line / 2, `fill="none" stroke="url(#rim)" stroke-width="${line}"`)}</svg>`;
}

function render(input, ...options) {
  const output = mkdtempSync(join(tmp, 'out-'));
  execFileSync(process.execPath, [cli, 'icon', input, '-o', output, ...options], { cwd: root, stdio: 'pipe', windowsHide: true });
  return output;
}

function png(size) {
  const source = join(tmp, `${size}.svg`);
  writeFileSync(source, windowsIcon(size));
  return readFileSync(join(render(source, '-p', String(size)), `${size}x${size}.png`));
}

function ico(images) {
  const header = Buffer.alloc(6 + images.length * 16);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);
  let offset = header.length;
  images.forEach(([size, data], i) => {
    const at = 6 + i * 16;
    header.writeUInt8(size % 256, at);
    header.writeUInt8(size % 256, at + 1);
    header.writeUInt16LE(1, at + 4);
    header.writeUInt16LE(32, at + 6);
    header.writeUInt32LE(data.length, at + 8);
    header.writeUInt32LE(offset, at + 12);
    offset += data.length;
  });
  return Buffer.concat([header, ...images.map(([, data]) => data)]);
}

try {
  const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256].map((size) => [size, png(size)]);
  const bySize = Object.fromEntries(sizes);
  writeFileSync(join(icons, 'icon.ico'), ico(sizes));
  writeFileSync(join(icons, '32x32.png'), bySize[32]);
  writeFileSync(join(icons, '128x128.png'), bySize[128]);
  writeFileSync(join(icons, '128x128@2x.png'), bySize[256]);
  writeFileSync(join(icons, 'icon.png'), png(512));
  writeFileSync(join(root, 'frontend/public/icon.png'), bySize[128]);
  copyFileSync(join(render(join(icons, 'macos/app.svg')), 'icon.icns'), join(icons, 'icon.icns'));
  copyFileSync(join(render(join(icons, 'macos/tray.svg'), '-p', '44'), '44x44.png'), join(icons, 'macos/tray.png'));
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
