// Records the demo: a title, the build's output, then each action of the
// demo page with a line of narration. Needs the demo served on :8000 and
// Playwright. Usage: node video/record.js OUT_DIR FUNCS_TXT
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');

const out = path.resolve(process.argv[2] || 'video/out');
const funcs = fs.readFileSync(process.argv[3] || '/dev/stdin', 'utf8');
const size = { width: 1920, height: 1080 };
const wait = ms => new Promise(r => setTimeout(r, ms));
const esc = s => s.replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' }[c]));

const card = (title, sub) => `<html><body style="margin:0;height:100vh;display:flex;flex-direction:column;
  justify-content:center;align-items:center;background:#0f1115;color:#e6e8ee;
  font:600 64px/1.2 ui-sans-serif,system-ui,sans-serif;text-align:center">
  <div>${title}</div><div style="font:400 30px/1.5 ui-sans-serif,system-ui,sans-serif;color:#8b93a7;margin-top:24px;max-width:1400px">${sub}</div></body></html>`;

const terminal = lines => `<html><body style="margin:0;height:100vh;background:#0f1115;display:flex;align-items:center;justify-content:center">
  <pre style="background:#000;color:#d6dbe5;padding:36px 44px;border-radius:14px;width:1640px;
  font:20px/1.6 ui-monospace,Menlo,monospace;white-space:pre-wrap">${lines}</pre></body></html>`;

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: size, recordVideo: { dir: out, size } });
  const page = await context.newPage();

  await page.setContent(card(
    '<span style="color:#8892bf">Laravel PHP</span> · <span style="color:#00add8">Laravel Go</span> · <span style="color:#e0703c">Laravel Rust</span>',
    'Laravel\'s own chirps app in all three languages, calling each other inside one Cairo binary.<br>One process, one SQLite file, one APP_KEY, no HTTP between them.'));
  await wait(5000);

  const g = '<span style="color:#4ade80">$</span> ';
  await page.setContent(terminal(
    `${g}scripts/build.sh      <span style="color:#8b93a7"># Cairo v0.15.2 + go/ (Laravel Go) + rust/ (Laravel Rust)</span>\n` +
    `${g}bin/cairo funcs\n${esc(funcs)}\n` +
    `${g}scripts/setup.sh && scripts/serve.sh\n<span style="color:#8b93a7">http server listening addr=127.0.0.1:8000</span>`));
  await wait(7000);

  await page.goto('http://127.0.0.1:8000/');
  // The page is made for a laptop: larger for a 1080p video.
  await page.evaluate(() => { document.body.style.zoom = '1.25'; });
  await wait(1500);
  const steps = [
    ['/api/v1/chirps/7', 'Laravel PHP answers from Eloquent, as usual.', 3500],
    ['/api/v1/go/chirps/7', 'The same chirp from Laravel Go: PHP runs the request through the Go app\'s own router and ORM, in the same process.', 4500],
    ['/api/v1/rust/chirps/7', 'And from Laravel Rust, through its Axum router and ORM.', 4000],
    ['/api/v1/all/chirps/7', 'All three at once: with async(), Go and Rust wait beside PHP\'s own query.', 4500],
    ['/api/v1/crypto', 'One APP_KEY: each framework decrypts what the others encrypt, and Go and Rust accept PHP\'s bcrypt hashes.', 5000],
    ['/api/v1/jobs/go/3', 'A Go background job: its Laravel Go handler calls Laravel PHP back for the author\'s card.', 5500],
    ['/api/v1/jobs/rust/4', 'The same from a Rust background job.', 5000],
  ];
  for (const [url, text, ms] of steps) {
    await page.evaluate(t => window.caption(t), text);
    await wait(900);
    await page.click(`button[data-url="${url}"]`);
    await wait(ms);
  }
  await page.evaluate(() => window.caption(''));

  await page.setContent(card('One binary. Three Laravels.',
    'Go and Rust code is linked into Cairo as native functions, and calls Laravel PHP back as handlers.<br>github.com/cairophp/laravel-polyglot-demo'));
  await wait(4500);

  const video = page.video();
  await context.close();
  await browser.close();
  console.log(await video.path());
})();
