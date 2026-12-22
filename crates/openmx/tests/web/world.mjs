// B161 (T73's shot.mjs, journal/2026-12-22-T73-webgl2-free09-near-detail): one shot of the web build in headless
// chromium, with a world mod put into the page's OPFS `mods/` first, for tests/web_world.rs.
// Made from crates/openmx/tests/web/gpu.mjs (same server, flags and disc pick); the mod's files are served under
// /modsrc/ and written into OPFS by a first visit to the same origin, then the page is opened with `?args=`.
//
//   node world.mjs <web dir> <pkg dir> <disc.iso> <mod dir> <mod path under mods/> <profile dir> <out.png> <query> <args> [chromium flag...]
//
// e.g. mod dir ~/repos/openmx/mods/tracks/world_mxu_free, mod path tracks/world_mxu_free, query webgl2.
// The viewport is 640x448 at one device pixel to one (OPENMX_SHOT_SIZE=w,h to change it). The shot is taken
// OPENMX_SHOT_SECONDS (default 8) after the page's first frame on the API asked for.
// Prints one JSON line: { state, gpu, drawn, written, lit, pixels, png }: `lit` how many of the screenshot's
// `pixels` are not black, as gpu.mjs counts them.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';

const [webdir, pkg, iso, moddir, modpath, profile, out, query, args, ...flags] = process.argv.slice(2);
const SECONDS = Number(process.env.OPENMX_SHOT_SECONDS ?? 8);
const [W, H] = (process.env.OPENMX_SHOT_SIZE ?? '640,448').split(',').map(Number);
const files = [];
const walk = (d, at) => {
  for (const e of fs.readdirSync(d, { withFileTypes: true })) {
    if (e.isDirectory()) walk(path.join(d, e.name), `${at}${e.name}/`);
    else files.push(`${at}${e.name}`);
  }
};
walk(moddir, '');

const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.svg': 'image/svg+xml',
  '.webmanifest': 'application/manifest+json', '.ttf': 'font/ttf' };
const server = http.createServer((req, res) => {
  let p = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  if (p === '/blank.html') {
    res.writeHead(200, { 'content-type': 'text/html' });
    res.end('<!doctype html><title>blank</title>');
    return;
  }
  if (p === '/modlist') {
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(JSON.stringify(files));
    return;
  }
  if (p.endsWith('/')) p += 'index.html';
  const f = p.startsWith('/modsrc/') ? path.join(moddir, path.normalize(p.slice(8)))
    : p.startsWith('/pkg/') ? path.join(pkg, path.normalize(p.slice(5))) : path.join(webdir, path.normalize(p));
  fs.readFile(f, (e, b) => {
    if (e) {
      res.writeHead(404);
      res.end();
      return;
    }
    // the disc read in place, as gpu.mjs: nothing of it copied into OPFS
    if (p === '/index.html') b = Buffer.from(String(b).replace('opfs = true;', 'opfs = false;'));
    res.writeHead(200, { 'content-type': types[path.extname(f)] ?? 'application/octet-stream' });
    res.end(b);
  });
}).listen(0, '127.0.0.1');
await new Promise(r => server.on('listening', r));
const origin = `http://127.0.0.1:${server.address().port}`;
const url = `${origin}/?args=${encodeURIComponent(args)}${query ? `&${query}` : ''}`;

const chrome = spawn('chromium', ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`,
  '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--disable-component-extensions-with-background-pages',
  '--disable-background-networking', `--window-size=${W},${H}`, ...flags, 'about:blank'],
  { stdio: ['ignore', 'ignore', 'pipe'] });
const fail = why => {
  console.error(why);
  chrome.kill();
  process.exit(1);
};
const wsUrl = await new Promise(resolve => {
  let buf = '';
  const late = setTimeout(() => fail(`chromium gave no DevTools address:\n${buf}`), 20000);
  chrome.stderr.on('data', d => {
    buf += d;
    const m = buf.match(/DevTools listening on (ws:\S+)/);
    if (m) {
      clearTimeout(late);
      resolve(m[1]);
    }
  });
});
const targets = await (await fetch(wsUrl.replace('ws://', 'http://').replace(/\/devtools.*/, '/json'))).json();
const ws = new WebSocket(targets.find(t => t.type === 'page').webSocketDebuggerUrl);
await new Promise(r => ws.addEventListener('open', r));
let id = 0;
const pending = new Map();
ws.addEventListener('message', ({ data }) => {
  const m = JSON.parse(data);
  if (m.id && pending.has(m.id)) {
    pending.get(m.id)(m);
    pending.delete(m.id);
  } else if (m.method === 'Runtime.exceptionThrown') console.error('page:', m.params.exceptionDetails.text);
  else if (m.method === 'Target.attachedToTarget') send('Runtime.enable', {}, m.params.sessionId);
  else if (m.method === 'Runtime.consoleAPICalled') console.error('console:', m.params.args.map(a => a.value ?? a.description).join(' '));
});
const send = (method, params = {}, sessionId) => new Promise(r => {
  const i = ++id;
  pending.set(i, r);
  ws.send(JSON.stringify({ id: i, method, params, ...(sessionId ? { sessionId } : {}) }));
});
const evaluate = async expression =>
  (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;
const data = async () => (await evaluate('({ ...document.body.dataset })')) ?? {};
const until = async (ok, ms) => {
  const t = Date.now();
  for (;;) {
    const d = await data();
    if (ok(d) || Date.now() - t > ms) return d;
    await new Promise(r => setTimeout(r, 200));
  }
};

await send('Runtime.enable');
await send('Page.enable');
await send('Page.addScriptToEvaluateOnNewDocument', { source: 'navigator.getGamepads = () => [];' });
await send('Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: false, flatten: true });
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false });

// first visit: the mod's files into OPFS mods/<modpath>/
await send('Page.navigate', { url: `${origin}/blank.html` });
await new Promise(r => setTimeout(r, 1500));
const written = await evaluate(`(async () => {
  const list = await (await fetch('/modlist')).json();
  let dir = await navigator.storage.getDirectory();
  for (const part of ['mods', ...${JSON.stringify(modpath)}.split('/')]) dir = await dir.getDirectoryHandle(part, { create: true });
  let n = 0;
  for (const rel of list) {
    const parts = rel.split('/');
    let d = dir;
    for (const p of parts.slice(0, -1)) d = await d.getDirectoryHandle(p, { create: true });
    const w = await (await d.getFileHandle(parts.at(-1), { create: true })).createWritable();
    await w.write(await (await fetch('/modsrc/' + rel)).blob());
    await w.close();
    n++;
  }
  return n;
})()`);
if (written !== files.length) fail(`wrote ${written} of ${files.length} mod files into OPFS`);

await send('Page.navigate', { url });
let d;
for (let picks = 0; picks < 3; picks++) {
  d = await until(d => ['asking', 'failed'].includes(d.state) || d.drawn || (d.state === 'started' && d.gpu === 'software'), 180000);
  if (d.state !== 'asking') break;
  const doc = await send('DOM.getDocument');
  const pick = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: '#pick' });
  await send('DOM.setFileInputFiles', { files: [iso], nodeId: pick.result.nodeId });
  await until(d => d.state !== 'asking', 20000);
}
if (d.state === 'failed' || !(d.drawn || d.gpu === 'software'))
  fail(`the page did not start drawing: ${JSON.stringify(d)} (${await evaluate("document.querySelector('#status')?.textContent")})`);
await new Promise(r => setTimeout(r, SECONDS * 1000));
d = await data();
const png = (await send('Page.captureScreenshot', { format: 'png' })).result.data;
fs.writeFileSync(out, Buffer.from(png, 'base64'));
// the screenshot's pixels read back in the page: how many are not black (gpu.mjs's count)
const [lit, pixels] = await evaluate(`(async () => {
  const b = await (await fetch('data:image/png;base64,${png}')).blob();
  const i = await createImageBitmap(b);
  const c = new OffscreenCanvas(i.width, i.height);
  const g = c.getContext('2d');
  g.drawImage(i, 0, 0);
  const p = g.getImageData(0, 0, i.width, i.height).data;
  let lit = 0;
  for (let k = 0; k < p.length; k += 4) if (p[k] + p[k + 1] + p[k + 2] > 24) lit++;
  return [lit, i.width * i.height];
})()`);
console.log(JSON.stringify({ state: d.state, gpu: d.gpu, drawn: d.drawn, written, lit, pixels, png: out }));
chrome.kill();
await new Promise(r => chrome.on('exit', r));
server.close();
// the shot is saved either way, but a page that fell back from the API asked for (a panic's software restart) fails
const fellBack = ['webgl2', 'software'].includes(query) && d.gpu !== query;
if (fellBack) console.error(`the page draws on ${d.gpu}, not ${query}: the shot is not the check's`);
process.exit(fellBack ? 1 : 0);
