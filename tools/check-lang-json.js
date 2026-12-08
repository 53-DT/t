'use strict';
// Same rules as the original tools/check-lang.js, applied to assets/lang/*.json
// (same keys, same {placeholders}, same array shapes as en.json).
const fs = require('fs');
const path = require('path');
const dir = path.join(__dirname, '..', 'assets', 'lang');
const load = (c) => JSON.parse(fs.readFileSync(path.join(dir, c + '.json'), 'utf8'));
const en = load('en');
const codes = fs.readdirSync(dir).filter((f) => /^[a-z]{2}\.json$/.test(f)).map((f) => f.slice(0, 2)).filter((c) => c !== 'en');
const ph = (s) => (String(s).match(/\{\w+\}/g) || []).sort().join(',');
let bad = 0;
function cmp(a, b, where, code) {
  for (const k of Object.keys(a)) {
    if (!(k in b)) { console.log(code + ': missing ' + where + k); bad++; continue; }
    if (typeof a[k] === 'object' && !Array.isArray(a[k])) { cmp(a[k], b[k], where + k + '.', code); continue; }
    if (Array.isArray(a[k])) { if (!Array.isArray(b[k]) || b[k].length !== a[k].length) { console.log(code + ': array shape ' + where + k); bad++; } continue; }
    if (typeof b[k] !== 'string' || !b[k].trim()) { console.log(code + ': empty ' + where + k); bad++; continue; }
    if (ph(a[k]) !== ph(b[k])) { console.log(code + ': placeholders differ in ' + where + k); bad++; }
  }
  for (const k of Object.keys(b)) if (!(k in a)) { console.log(code + ': extra key ' + where + k); bad++; }
}
for (const c of codes) { cmp(en, load(c), '', c); if (String(load(c).sizeUnits).split(',').length !== 5) { console.log(c + ': sizeUnits'); bad++; } }
console.log(bad ? bad + ' problem(s)' : 'ok: ' + codes.length + ' languages checked against en (' + Object.keys(en).length + ' top-level keys)');
process.exit(bad ? 1 : 0);
