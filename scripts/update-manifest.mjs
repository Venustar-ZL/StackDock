// Writes latest.json, which installed copies read to update themselves, after checking every
// update package against the public key in tauri.conf.json.
// Usage: node scripts/update-manifest.mjs <release directory> <directory with .sig files>...
import { createHash, createPublicKey, verify } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPOSITORY = 'https://github.com/Venustar-ZL/StackDock';
const PLATFORMS = {
  'windows-x86_64': '_x64-setup.exe',
  'darwin-aarch64': '_aarch64.app.tar.gz',
  'darwin-x86_64': '_x64.app.tar.gz',
};
const SPKI_ED25519 = Buffer.from('302a300506032b6570032100', 'hex');
const text = (encoded) => Buffer.from(encoded, 'base64').toString('utf8');

/** Checks a minisign signature as the updater does and returns its trusted comment. */
export function verifySignature(data, signature, pubkey) {
  const key = Buffer.from(text(pubkey).split('\n')[1], 'base64');
  const [, line, comment, global] = text(signature).split('\n');
  const signed = Buffer.from(line, 'base64');
  if (signed.subarray(0, 2).toString() !== 'ED') throw new Error('Unexpected signature type');
  if (!signed.subarray(2, 10).equals(key.subarray(2, 10))) {
    throw new Error('Signed with a different key than the one in tauri.conf.json');
  }
  const publicKey = createPublicKey({
    key: Buffer.concat([SPKI_ED25519, key.subarray(10)]),
    format: 'der',
    type: 'spki',
  });
  const trusted = comment.trimEnd().replace(/^trusted comment: /, '');
  const signatureBytes = signed.subarray(10);
  const digest = createHash('blake2b512').update(data).digest();
  if (
    !verify(null, digest, publicKey, signatureBytes) ||
    !verify(
      null,
      Buffer.concat([signatureBytes, Buffer.from(trusted)]),
      publicKey,
      Buffer.from(global, 'base64'),
    )
  ) {
    throw new Error('Invalid signature');
  }
  return trusted;
}

function main([release, ...signatureDirs]) {
  const config = JSON.parse(
    readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'),
  );
  const { pubkey } = config.plugins.updater;
  if (!pubkey) {
    console.log('No update key in tauri.conf.json: this release has no in-app update.');
    return;
  }
  const { version, productName } = config;
  const files = signatureDirs.filter(existsSync).flatMap((dir) =>
    readdirSync(dir).map((name) => ({ name, path: join(dir, name) })),
  );
  const platforms = {};
  for (const [platform, suffix] of Object.entries(PLATFORMS)) {
    const name = `${productName}_${version}${suffix}`;
    const found = files.find((file) => file.name === `${name}.sig`);
    if (!found) throw new Error(`Missing signature for ${name}`);
    const signature = readFileSync(found.path, 'utf8').trim();
    const comment = verifySignature(readFileSync(join(release, name)), signature, pubkey);
    if (!comment.split('\t').includes(`version:${version}`)) {
      throw new Error(`${name} was not signed for version ${version}`);
    }
    platforms[platform] = {
      signature,
      url: `${REPOSITORY}/releases/download/v${version}/${name}`,
    };
  }
  const manifest = { version, pub_date: new Date().toISOString(), platforms };
  writeFileSync(join(release, 'latest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
  console.log(`Verified ${Object.keys(platforms).length} signatures and wrote latest.json`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
