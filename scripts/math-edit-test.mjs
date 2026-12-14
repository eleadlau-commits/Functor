import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(join(here, '../web/package.json'));
const { chromium } = require('playwright');
const root = join(here, '../web/dist');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.svg': 'image/svg+xml' };
const server = createServer(async (req, res) => { const path = join(root, decodeURIComponent(new URL(req.url, 'http://x').pathname).replace(/\/$/, '/index.html')); try { const body = await readFile(path); res.writeHead(200, { 'content-type': types[extname(path)] || 'application/octet-stream' }); res.end(body); } catch { res.writeHead(404); res.end(); } });
await new Promise((r) => server.listen(0, r));
const url = `http://127.0.0.1:${server.address().port}/`;
const b = await chromium.launch();
let failed = 0;
{
const p = await b.newPage({ viewport: { width: 1400, height: 900 } });
await p.goto(url);
await p.waitForSelector('.status.ok', { timeout: 15000 });
await p.addStyleTag({ content: '.mf-caret{animation:none!important}' });
const list = [
  'a + b = c', 'x^2 + y^2', 'x_i^2', 'fr.(a, b) + 1', 'fr.(a + b, c d)', 'rt.(x + 1)', 'alpha + beta',
  'sin(x) + cos(y)', 'f(x, y)', 'sum_(i = 1)^n a_i', 'e^(i pi) + 1 = 0', 'x y z', '"text" + x', 'a quad b',
  'fr.(1, fr.(2, 3))', 'x^(fr.(1, 2))', 'norm(v)', 'lim_(x -> 0) f(x)', 'int_0^1 f(x) dif x', '123 + 45', 'x_(i j)^(2 k)', 'a_n b_m', 'fr.(x^2, y_1)', 'rt.(fr.(a, b))', 'theta.hat + F.frak', 'P(A | B) = fr.(P(A sect B), P(B))', 'f\'(x)', 'x^2_i',
];
const caret = () => p.evaluate(() => { const c = document.querySelector('.mf .mf-caret'); if (!c) return null; const r = c.getBoundingClientRect(); return [Math.round(r.x * 2) / 2, Math.round(r.y), Math.round(r.height)]; });
let bad = 0;
await p.click('.cm-content');
await p.keyboard.press('Control+a');
await p.keyboard.insertText('---\nfunctor: 1\n---\n\nStart\n\n' + list.map((f) => `$$\n${f}\n$$\n`).join('\n') + '\nEnd');
await p.waitForTimeout(800);
await p.click('#notepad');
await p.waitForTimeout(800);
for (let n = 0; n < list.length; n++) {
  const f = list[n];
  const w = p.locator('.cm-np-display').nth(n);
  await w.scrollIntoViewIfNeeded();
  const bb = await w.locator('svg').boundingBox();
  await p.mouse.click(bb.x + bb.width + 5, bb.y + bb.height / 2);
  await p.waitForTimeout(150);
  await p.keyboard.press('Home');
  await p.waitForTimeout(50);
  const stops = [];
  for (let k = 0; k < 60; k++) {
    const c = await caret();
    if (!c) break;
    stops.push(c);
    await p.keyboard.press('ArrowRight');
    await p.waitForTimeout(20);
  }
  const back = [];
  await p.keyboard.press('ArrowLeft');
  for (let k = 0; k < 60; k++) {
    const c = await caret();
    if (!c) break;
    back.push(c);
    await p.keyboard.press('ArrowLeft');
    await p.waitForTimeout(20);
  }
  const notes = [];
  if (back.reverse().map(String).join() !== stops.map(String).join()) notes.push(`left walk differs: ${back.length} vs ${stops.length}`);
  {
    const w1 = p.locator('.cm-np-display').nth(n);
    const b1 = await w1.locator('svg').boundingBox();
    await p.mouse.click(b1.x + b1.width + 5, b1.y + b1.height / 2);
    await p.waitForTimeout(120);
  }
  for (let k = 1; k < stops.length; k++) {
    const [a, z] = [stops[k - 1], stops[k]];
    if (a.join() === z.join()) notes.push(`same spot at ${k}`);
    else if (z[0] < a[0] - 1 && Math.abs(z[1] - a[1]) < 3) notes.push(`goes back at ${k} (${a[0]}->${z[0]})`);
  }
  const loose = await p.evaluate(() => document.querySelector('.mf') ? 1 : 0);
  if (!loose) {
    const w2 = p.locator('.cm-np-display').nth(n);
    const bb2 = await w2.locator('svg').boundingBox();
    await p.mouse.click(bb2.x + 1, bb2.y + bb2.height / 2);
    await p.waitForTimeout(120);
  }
  for (let k = 0; k < stops.length; k++) {
    const [x, y, h] = stops[k];
    await p.mouse.click(x + 0.5, y + h / 2);
    await p.waitForTimeout(25);
    const c = await caret();
    if (!c || Math.abs(c[0] - stops[k][0]) > 1 || c[1] !== stops[k][1] || c[2] !== stops[k][2]) notes.push(`click ${k} [${stops[k]}] -> [${c}]`);
  }
  await p.keyboard.press('Escape');
  await p.waitForTimeout(80);
  if (notes.length) bad++;
  console.log(`${f}: ${stops.length} stops${notes.length ? '\n   ' + notes.join('\n   ') : ' ok'}`);
}
console.log('cursor: formulas with problems:', bad, 'of', list.length);
failed += bad;
await p.close();
}
{
const ctx = await b.newContext({ viewport: { width: 1400, height: 1000 }, permissions: ['clipboard-read', 'clipboard-write'] });
const p = await ctx.newPage();
const errs = [];
p.on('pageerror', (e) => errs.push(e.message));
await p.goto(url);
await p.waitForSelector('.status.ok', { timeout: 15000 });
const T = (s) => ({ type: s });
const K = (k) => ({ key: k });
const cases = [
  ['a', [T('+b')], 'a + b'],
  ['x', [T('^2'), K('ArrowRight'), T('+1')], 'x^2 + 1'],
  ['y', [T('+a/b'), K('ArrowRight'), T('+c')], 'y + fr.(a, b) + c'],
  ['x y z', [K('ArrowLeft'), K('Backspace')], 'x z'],
  ['alpha + 1', [K('Home'), K('ArrowRight'), K('Backspace')], '+ 1'],
  ['fr.(a, b)', [K('Backspace'), K('Backspace')], 'fr.(a, )'],
  ['a + b + c', [K('Home'), K('Shift+ArrowRight'), K('Shift+ArrowRight'), K('Shift+ArrowRight'), K('Backspace')], '+ c'],
  ['a + b', [K('Control+a'), T('z')], 'z'],
  ['a + b', [K('Control+a'), K('Control+c'), K('End'), T('+'), K('Control+v')], 'a + b + a + b'],
  ['q', [T('+rt.(x')], 'q + rt.(x)'],
  ['a', [K('Tab'), T('b')], 'a quad b'],
  ['a + b', [K('Home'), K('Delete')], '+ b'],
  ['fr.(, )', [K('Home'), K('Control+ArrowRight'), T('1'), K('Control+ArrowRight'), T('2')], 'fr.(1, 2)'],
  ['fr.(a, b)', [K('ArrowLeft'), K('ArrowUp'), T('c')], 'fr.(a c, b)'],
  ['m', [T('+F.frak')], 'm + F.frak'],
  ['n', [T('+F.zzq'), K('ArrowLeft'), K('ArrowRight')], 'n + "F.zzq"'],
  ['g', [T('+f(x')], 'g + f(x)'],
  ['x^2', [K('ArrowLeft'), K('ArrowLeft'), K('ArrowLeft'), T('y')], 'x y^2'],
  ['x^2', [K('ArrowLeft'), T('3')], 'x^23'],
  ['a b', [T('pq'), K('ArrowLeft'), T('e')], 'a b p e q'],
  ['3', [T('+152'), K('ArrowLeft'), K('ArrowLeft'), K('Backspace')], '3 + 52'],
  ['k', [T('+77'), K('Home'), K('ArrowRight'), K('ArrowRight'), K('ArrowRight'), T('1')], 'k + 717'],
  ['sum_(i = 1)^n a_i', [K('Home'), K('ArrowRight'), K('ArrowRight'), T('k')], 'sum_(k i = 1)^n a_i'],
  ['x', [T('+12'), K('ArrowLeft'), T('5')], 'x + 152'],
  ['e', [T('+2^'), K('Backspace'), T('x')], 'e + 2 x'],
  ['a', [K('Shift+Home'), K('Control+x'), T('b'), K('Control+v')], 'b a'],
];
const src = '---\nfunctor: 1\n---\n\n' + cases.map(([s], i) => `L${i}: $${s || ' '}$ end`).join('\n\n') + '\n';
await p.click('.cm-content');
await p.keyboard.press('Control+a');
await p.keyboard.insertText(src);
await p.waitForTimeout(800);
await p.click('#notepad');
await p.waitForTimeout(800);
for (let i = 0; i < cases.length; i++) {
  const w = p.locator('.cm-np-math').nth(i);
  await w.scrollIntoViewIfNeeded();
  const bb = await w.locator('svg').boundingBox();
  await p.mouse.click(bb.x + bb.width - 1, bb.y + bb.height / 2);
  await p.waitForTimeout(120);
  await p.keyboard.press('End');
  for (const s of cases[i][1]) {
    if (s.type) await p.keyboard.type(s.type, { delay: 15 });
    else await p.keyboard.press(s.key);
    await p.waitForTimeout(40);
  }
  await p.waitForTimeout(100);
  await p.keyboard.press('Escape');
  await p.waitForTimeout(120);
}
await p.click('#notepad');
await p.waitForTimeout(300);
const text = await p.evaluate(() => [...document.querySelectorAll('.cm-line')].map((l) => l.textContent).join('\n'));
let bad = 0;
cases.forEach(([s, , want], i) => {
  const m = new RegExp(`L${i}: \\$([^$]*)\\$`).exec(text);
  const got = m ? m[1].trim() : '(missing)';
  if (got !== want) bad++;
  console.log(got === want ? 'ok  ' : 'BAD ', `${s} -> ${got}${got === want ? '' : '   want ' + want}`);
});
console.log('editing: bad', bad, 'of', cases.length, 'errors', errs);
failed += bad + errs.length;
}
{
const p = await b.newPage({ viewport: { width: 1200, height: 700 } });
const errs = []; p.on('pageerror', (e) => errs.push(e.message));
await p.goto(url);
await p.waitForSelector('.status.ok', { timeout: 15000 });
const src = async () => { await p.click('#notepad'); await p.waitForTimeout(200); const t = await p.evaluate(() => [...document.querySelectorAll('.cm-line')].slice(4).map((l) => l.textContent).join('|')); await p.click('#notepad'); await p.waitForTimeout(300); return t; };
await p.click('.cm-content');
await p.keyboard.press('Control+a');
await p.keyboard.insertText('---\nfunctor: 1\n---\n\nOne $fr.(a, b)$ two\n\nEnd\n\n$$\nx^2\n$$\nAfter');
await p.waitForTimeout(500);
await p.click('#notepad');
await p.waitForTimeout(500);
const m = await p.locator('.cm-np-math').first().boundingBox();
await p.mouse.click(m.x + m.width + 3, m.y + m.height / 2);
await p.waitForTimeout(100);
await p.keyboard.press('Home');
for (let i = 0; i < 4; i++) await p.keyboard.press('ArrowRight');
await p.keyboard.press('Escape');
const cm = await p.locator('.cm-np-math').first().boundingBox();
await p.mouse.click(cm.x + cm.width + 2, cm.y + cm.height / 2);
await p.waitForTimeout(100);
const inMath = await p.evaluate(() => !!document.querySelector('.mf'));
if (inMath) { await p.keyboard.press('Escape'); await p.waitForTimeout(100); }
await p.keyboard.press('Backspace');
await p.waitForTimeout(150);
const chosen1 = await p.locator('.cm-np-chosen').count();
await p.keyboard.press('Backspace');
await p.waitForTimeout(200);
const un = await src();
await p.keyboard.press('Control+m');
await p.waitForTimeout(300);
await p.keyboard.press('Escape');
await p.waitForTimeout(200);
const back = await src();
await p.click('text=End');
await p.keyboard.press('End');
await p.keyboard.type(' x $');
await p.waitForTimeout(200);
await p.keyboard.press('Escape');
await p.waitForTimeout(200);
const kept = await src();
const boxes = await p.locator('.cm-np-box').count();
await p.locator('.cm-np-void').first().click();
await p.waitForTimeout(200);
await p.keyboard.press('Backspace');
await p.waitForTimeout(200);
const gone = await src();
await p.click('text=After');
await p.keyboard.press('Home');
await p.keyboard.press('Backspace');
await p.waitForTimeout(150);
const chosen2 = await p.locator('.cm-np-chosen').count();
await p.keyboard.press('Backspace');
await p.waitForTimeout(150);
const dun = await src();
const checks = [
  ['Backspace after a formula selects it', chosen1 === 1],
  ['second Backspace unwraps it to text', un.startsWith('One fr.(a, b) two')],
  ['Ctrl+M wraps it again', back.startsWith('One $fr.(a, b)$ two')],
  ['empty math stays as a box', kept.includes('End x $ $') && boxes === 1],
  ['Backspace in empty math deletes it', gone.includes('End x ||') && !gone.includes('$ $')],
  ['Backspace below display math selects it', chosen2 === 1],
  ['display math unwraps to its lines', dun.endsWith('x^2|After')],
];
for (const [name, okay] of checks) console.log(okay ? 'ok  ' : 'BAD ', name);
failed += checks.filter((c) => !c[1]).length + errs.length;
await p.close();
}
await b.close();
server.close();
if (failed) {
  console.error('math editing test failed');
  process.exit(1);
}
console.log('math editing test passed');
