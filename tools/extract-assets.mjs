// 从网页版 src/art-data.ts 解码全部美术 PNG 到 rust-desktop/assets/art/
// 并生成 rust-desktop/src/art_gen.rs（include_bytes! 注册表，编译期内嵌）
// 用法：node tools/extract-assets.mjs（在 rust-desktop 目录下）
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const here = path.dirname(fileURLToPath(import.meta.url));
const artDataPath = path.resolve(here, '../../src/art-data.ts');
const outDir = path.resolve(here, '../assets/art');
const genPath = path.resolve(here, '../src/art_gen.rs');

const text = readFileSync(artDataPath, 'utf8');
const re = /'([^']+\.png)':\s*'data:image\/png;base64,([A-Za-z0-9+/=]+)'/g;

mkdirSync(outDir, { recursive: true });
const files = [];
let m;
while ((m = re.exec(text)) !== null) {
  writeFileSync(path.join(outDir, m[1]), Buffer.from(m[2], 'base64'));
  files.push(m[1]);
}
files.sort();

// 生成 include_bytes! 注册表（键名与网页版 assets.ts 的文件名一致）
const lines = files.map(
  (f) => `  ("${f.slice(0, -4)}", include_bytes!("../assets/art/${f}")),`,
);
const gen = `// 自动生成，勿手改 —— 由 tools/extract-assets.mjs 从网页版 art-data.ts 生成
// 键名不带 .png，与网页版 assets.ts 的 URLS 键一致
pub static ART_BYTES: &[(&str, &[u8])] = &[
${lines.join('\n')}
];
`;
writeFileSync(genPath, gen);
console.log(`decoded ${files.length} PNGs -> ${outDir}`);
console.log(`wrote ${genPath}`);
