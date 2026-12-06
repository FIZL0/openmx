// The on-screen pad's buzz (F108b; crates/openmx/tests/web.rs, `the_touch_pad_buzzes`) in headless chromium with a
// phone's touch screen emulated, as touch.mjs: web/ served on loopback, the page told the game started (no disc and no
// game module), `navigator.vibrate` swapped for a counter before the page's scripts run, then fingers put down through
// CDP's touch input.
//
//   node touch_buzz.mjs <web dir> <scratch profile dir>
//
// Prints one JSON line of the buzzes each step asked for, each a list of their milliseconds joined by spaces:
// { press, edge, held, rearmed, off, firefox }.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';

const [webdir, profile] = process.argv.slice(2);
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.svg': 'image/svg+xml',
  '.webmanifest': 'application/manifest+json', '.ttf': 'font/ttf', '.png': 'image/png' };
const server = http.createServer((req, res) => {
  let p = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  if (p.endsWith('/')) p += 'index.html';
  fs.readFile(path.join(webdir, path.normalize(p)), (e, b) => {
    if (e) {
      res.writeHead(404);
      res.end();
      return;
    }
    res.writeHead(200, { 'content-type': types[path.extname(p)] ?? 'application/octet-stream' });
    res.end(b);
  });
}).listen(0, '127.0.0.1');
await new Promise(r => server.on('listening', r));
const url = `http://127.0.0.1:${server.address().port}/`;

// No extensions nor background networking, as page.mjs (K7, K9).
const chrome = spawn('chromium', ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`,
  '--no-first-run', '--no-default-browser-check', '--disable-extensions',
  '--disable-component-extensions-with-background-pages', '--disable-background-networking', '--hide-scrollbars', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const fail = why => {
  console.error(why);
  chrome.kill();
  process.exit(1);
};
process.on('uncaughtException', e => fail(e.stack ?? String(e)));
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
  } else if (m.method === 'Runtime.exceptionThrown') console.error('page:', JSON.stringify(m.params.exceptionDetails));
});
const send = (method, params = {}) => new Promise(r => {
  const i = ++id;
  pending.set(i, r);
  ws.send(JSON.stringify({ id: i, method, params }));
});
const evaluate = async expression =>
  (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;
const frames = () => evaluate('new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r(true))))');
const touch = (type, points) => send('Input.dispatchTouchEvent', { type, touchPoints: points });
const centre = sel => evaluate(`(() => { const r = document.querySelector('${sel}').getBoundingClientRect();
  return { x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width }; })()`);
// the buzzes asked for since the last call, their milliseconds joined by spaces
const buzzes = () => evaluate('window.buzzes.splice(0).join(" ")');

await send('Runtime.enable');
await send('Page.enable');
// No pad of the machine's reaches the page (K13, as touch.mjs); `navigator.vibrate` counts, before touch.js reads it.
await send('Page.addScriptToEvaluateOnNewDocument', {
  source: 'navigator.getGamepads = () => []; window.buzzes = []; navigator.vibrate = ms => (window.buzzes.push(ms), true);',
});
await send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 5 });
await send('Emulation.setDeviceMetricsOverride', { width: 844, height: 390, deviceScaleFactor: 1, mobile: true,
  screenOrientation: { type: 'landscapePrimary', angle: 90 } });
const open = async () => {
  await send('Page.navigate', { url });
  for (let t = Date.now(); !['asking', 'menu'].includes(await evaluate('document.body?.dataset.state ?? ""')); ) {
    if (Date.now() - t > 20000) fail('the page never came up');
    await new Promise(r => setTimeout(r, 100));
  }
  await evaluate(`document.body.dataset.state = 'started'`);
  await frames();
  if (!(await evaluate('window.openmxTouch.shown()'))) fail('the pad is not shown');
};

// a tap on GAS
const tapGas = async () => {
  const gas = await centre('[data-b="r2"]');
  await touch('touchStart', [{ x: gas.x, y: gas.y, id: 1 }]);
  await frames();
  await touch('touchEnd', []);
  await frames();
};
// the thumb down in the stick's area, then moved right by each of `reaches`, in the stick's radius (the radius read
// while it is down, the base the size it rides at)
const at = { x: 140, y: 280 };
const stickDown = async () => {
  await touch('touchStart', [{ x: at.x, y: at.y, id: 2 }]);
  await frames();
};
const stickMove = async reaches => {
  const R = (await centre('#touch .base')).w / 2;
  for (const k of reaches) await touch('touchMove', [{ x: at.x + k * R, y: at.y, id: 2 }]);
  await frames();
};
const stickTo = async reaches => {
  await stickDown();
  await stickMove(reaches);
};
const stickUp = async () => {
  await touch('touchEnd', []);
  await frames();
};

const found = {};
await open();
await buzzes();
await tapGas();
found.press = await buzzes();
// half way, then past the edge: one buzz
await stickTo([0.5, 1.2]);
found.edge = await buzzes();
// further out, back to 95% (still armed off) and out again: nothing
await stickMove([1.5, 0.95, 1.3]);
found.held = await buzzes();
// back under 90% and out again: one more
await stickMove([0.5, 1.1]);
found.rearmed = await buzzes();
await stickUp();

// the Vibration setting off, as the game sends it (web_host.rs `touch_buzz`, through index.html)
await evaluate('window.openmxTouchBuzz(false)');
await tapGas();
await stickTo([0.5, 1.2]);
await stickUp();
found.off = await buzzes();
await evaluate('window.openmxTouchBuzz(true)');

// Firefox for Android: `navigator.vibrate` there never vibrates, so the page never asks
await send('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Android 14; Mobile; rv:133.0) Gecko/133.0 Firefox/133.0' });
await open();
await tapGas();
await stickTo([0.5, 1.2]);
await stickUp();
found.firefox = await buzzes();

console.log(JSON.stringify(found));
chrome.kill();
await new Promise(r => chrome.on('exit', r));
server.close();
process.exit(0);
