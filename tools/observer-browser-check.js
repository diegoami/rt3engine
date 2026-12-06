#!/usr/bin/env node
// Browser check of the observer client (#109, #110): layout at phone and
// zoomed widths, and the Economy panel with cargo lists shorter and longer
// than twelve. It serves the client file and a synthetic /api/state (no
// installation, no save) and drives Chromium through Playwright.
//
//   node tools/observer-browser-check.js [path/to/observer.html]
//
// Needs `playwright` (and its Chromium) resolvable by node; not a project
// dependency and not run by `make test`. Exits 1 on the first failed check.
'use strict';
const fs = require('fs');
const http = require('http');
const path = require('path');
const { chromium } = require('playwright');

const file = process.argv[2] || path.join(__dirname, '../crates/rt3ctl/src/observer.html');
const html = fs.readFileSync(file);
// A 1x1 PNG for the map; the client scales it.
const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==', 'base64');

let scenario = {};
function snapshot() {
  const names = Array.from({ length: scenario.cargo }, (_, i) => `Cargo type ${String(i + 1).padStart(2, '0')}`);
  scenario.beat = (scenario.beat || 0) + 1;
  return {
    tick: scenario.finished ? 720 : 5, month: scenario.finished ? 24 : 0, months: 24, horizon_ticks: 720,
    running: !scenario.finished && !!scenario.running, finished: !!scenario.finished, speed: 10,
    companies: { player: { cash: 1234.5, trips: 1 }, competitor: { cash: 99.25, trips: 0 } },
    trains: { player: { tick: 5, distance: 12.3, speed: 4.5 }, competitor: null },
    // Stock and price change on every poll, so a poll that rebuilt the rows would show.
    cargo: names.map((name, i) => ({ name, stock: 9000 + i + scenario.beat, price: 30000.5 + i * 1000 + scenario.beat })),
    state_sha256: 'ab'.repeat(32),
  };
}
const server = http.createServer((req, res) => {
  if (req.url === '/' || req.url === '/index.html') { res.setHeader('content-type', 'text/html'); res.end(html); }
  else if (req.url === '/api/map.png') { res.setHeader('content-type', 'image/png'); res.end(png); }
  else if (req.url === '/api/state') { res.setHeader('content-type', 'application/json'); res.end(JSON.stringify(snapshot())); }
  else if (req.url === '/api/control') { res.setHeader('content-type', 'application/json'); res.end('{"ok":true}'); }
  else { res.statusCode = 404; res.end('not found'); }
});

let failures = 0;
function check(ok, what) {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
  if (!ok) failures++;
}

(async () => {
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const url = `http://127.0.0.1:${server.address().port}/`;
  const browser = await chromium.launch();
  const open = async (width, cargo, extra = {}) => {
    scenario = { cargo, ...extra };
    const context = await browser.newContext({ viewport: { width, height: 800 } });
    const page = await context.newPage();
    await page.goto(url);
    await page.waitForFunction(() => document.getElementById('clock').textContent !== ''); // the first state is in
    return { page, context };
  };

  // #109: no horizontal page scroll, everything inside the viewport.
  for (const width of [320, 360, 480, 760, 761, 1024, 1440]) {
    const { page, context } = await open(width, 41);
    const m = await page.evaluate(() => ({
      scroll: document.documentElement.scrollWidth,
      inner: window.innerWidth,
      outside: [...document.querySelectorAll('section, header, button, input, h1, #clock, #status')]
        .filter((el) => el.getBoundingClientRect().right > window.innerWidth + 0.5 || el.getBoundingClientRect().left < -0.5)
        .map((el) => el.id || el.tagName),
      map: document.getElementById('map').getBoundingClientRect(),
      trains: document.getElementById('trains').closest('section').getBoundingClientRect(),
    }));
    check(m.scroll <= m.inner, `${width}px: page does not scroll sideways (${m.scroll} <= ${m.inner})`);
    check(m.outside.length === 0, `${width}px: every panel and control inside the viewport${m.outside.length ? ' (outside: ' + m.outside + ')' : ''}`);
    const twoColumns = Math.abs(m.map.top - m.trains.top) < 40;
    check(twoColumns === (width > 760), `${width}px: ${width > 760 ? 'two columns' : 'one column'} (map and Trains ${twoColumns ? 'side by side' : 'stacked'})`);
    await context.close();
  }

  // #110: the Economy panel.
  for (const cargo of [5, 12, 13, 41]) {
    const { page, context } = await open(1024, cargo);
    const rows = () => page.locator('#economy tbody tr').count();
    const long = cargo > 12;
    check((await rows()) === Math.min(cargo, 12), `${cargo} cargo: ${Math.min(cargo, 12)} rows at first`);
    check((await page.locator('#cargoMore').isVisible()) === long, `${cargo} cargo: the show-all button is ${long ? 'shown' : 'hidden'}`);
    const heads = await page.locator('#economy thead th').allTextContents();
    check(heads.join('|') === 'Cargo|Stock|Price', `${cargo} cargo: columns are headed Cargo, Stock, Price`);
    if (long) {
      // Keyboard only: Tab to the button, open the list, find the last cargo.
      await page.locator('#cargoMore').focus();
      await page.keyboard.press('Enter');
      check((await rows()) === cargo, `${cargo} cargo: Enter on the button shows all ${cargo}`);
      check((await page.locator('#cargoMore').getAttribute('aria-expanded')) === 'true', `${cargo} cargo: aria-expanded is true`);
      await page.keyboard.press('Tab');
      const onBox = await page.evaluate(() => document.activeElement.id);
      check(onBox === 'economyBox', `${cargo} cargo: Tab reaches the scrollable list`);
      await page.keyboard.press('End');
      await page.waitForTimeout(600); // the browser may scroll smoothly
      const last = page.locator('#economy tbody tr').last();
      const visible = await last.evaluate((row) => {
        const box = document.getElementById('economyBox').getBoundingClientRect();
        const r = row.getBoundingClientRect();
        return r.top >= box.top - 1 && r.bottom <= box.bottom + 1;
      });
      check(visible, `${cargo} cargo: End scrolls the last cargo into view`);
      const lastText = await last.locator('td').allTextContents();
      check(lastText[0] === `Cargo type ${cargo}` && /^\d+$/.test(lastText[1]) && /^[\d.]+$/.test(lastText[2]),
        `${cargo} cargo: the last row names its cargo, stock and price (${lastText.join(' / ')})`);
      // Through the next polls: same expanded view, same focus, same scroll, new numbers.
      const before = await page.evaluate(() => ({ top: document.getElementById('economyBox').scrollTop, focus: document.activeElement.id }));
      await page.waitForTimeout(1300);
      const after = await page.evaluate(() => ({ top: document.getElementById('economyBox').scrollTop, focus: document.activeElement.id }));
      check(after.top === before.top && after.focus === before.focus && before.top > 0, `${cargo} cargo: a poll keeps the scroll (${after.top}) and focus (${after.focus})`);
      const lastAfter = await page.locator('#economy tbody tr').last().locator('td').allTextContents();
      check(lastAfter[1] !== lastText[1] && (await rows()) === cargo, `${cargo} cargo: the poll updated the numbers in place`);
      await page.locator('#cargoMore').focus();
      await page.keyboard.press('Enter');
      check((await rows()) === 12, `${cargo} cargo: the button folds the list back to 12`);
    }
    await context.close();
  }

  // #108 on the page: a finished run says so and offers Reset.
  {
    const { page, context } = await open(360, 41, { finished: true });
    await page.waitForFunction(() => document.getElementById('status').textContent.includes('Run complete'));
    check(await page.locator('#start').isDisabled() && await page.locator('#step').isDisabled(), 'finished: Start and Step are disabled');
    check(await page.locator('#reset').isEnabled() && (await page.locator('#reset').getAttribute('class')) === 'attn', 'finished: Reset is enabled and marked');
    await context.close();
  }

  await browser.close();
  server.close();
  console.log(failures === 0 ? 'all checks passed' : `${failures} check(s) failed`);
  process.exit(failures === 0 ? 0 : 1);
})().catch((error) => { console.error(error); process.exit(1); });
