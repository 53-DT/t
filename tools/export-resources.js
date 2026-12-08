'use strict';
// Dev-time tool (Node >= 10, NOT part of the shipped app): converts the original
// NetFiles JavaScript resources into JSON that the Rust app embeds/loads.
//   node tools/export-resources.js
// Reads  reference/original-netfiles-webos/app/src/{lang/*.js,icons.js,i18n.js}
// Writes assets/lang/<code>.json, assets/lang/index.json, assets/icons.json
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '..');
const src = path.join(root, 'reference', 'original-netfiles-webos', 'app', 'src');
const out = path.join(root, 'assets');

function loadEsm(file) {
  const code = fs.readFileSync(file, 'utf8').replace(/export default/, 'module.exports =');
  const m = { exports: {} };
  new Function('module', 'exports', code)(m, m.exports);
  return m.exports;
}

fs.mkdirSync(path.join(out, 'lang'), { recursive: true });
const i18n = fs.readFileSync(path.join(src, 'i18n.js'), 'utf8');
const langs = [];
const listBlock = /export const LANGS = \[([\s\S]*?)\];/.exec(i18n)[1];
const re = /\['([a-z]{2})', '([^']+)'\]/g;
let m;
while ((m = re.exec(listBlock))) langs.push({ code: m[1], name: m[2] });
const rtl = ['fa', 'ar', 'he', 'ur'];
for (const l of langs) {
  const pack = loadEsm(path.join(src, 'lang', l.code + '.js'));
  fs.writeFileSync(path.join(out, 'lang', l.code + '.json'), JSON.stringify(pack, null, 1) + '\n');
}
fs.writeFileSync(path.join(out, 'lang', 'index.json'), JSON.stringify({
  fallback: 'en',
  languages: langs.map((l) => ({ code: l.code, name: l.name, rtl: rtl.indexOf(l.code) >= 0 })),
}, null, 1) + '\n');

const ic = fs.readFileSync(path.join(src, 'icons.js'), 'utf8');
const block = /const P = \{([\s\S]*?)\n\};/.exec(ic)[1];
const icons = {};
const ire = /^\s*([a-z0-9]+): '((?:[^'\\]|\\.)*)',?$/gm;
while ((m = ire.exec(block))) icons[m[1]] = m[2].replace(/\\'/g, "'");
const kinds = {};
const kblock = /const KIND = \{([\s\S]*?)\n\};/.exec(ic)[1];
const kre = /^\s*([a-z]+): \/(.*)\/i,?$/gm;
while ((m = kre.exec(kblock))) kinds[m[1]] = m[2];
fs.writeFileSync(path.join(out, 'icons.json'), JSON.stringify({ viewBox: 24, strokeWidth: 1.8, icons, kinds }, null, 1) + '\n');
console.log('languages:', langs.length, 'icons:', Object.keys(icons).length, 'kinds:', Object.keys(kinds).join(','));
