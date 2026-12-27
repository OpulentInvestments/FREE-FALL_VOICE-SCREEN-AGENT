/** Exercise the installed Windows webview with synthetic local files. */
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer as createHttpServer } from 'node:http';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { setTimeout as delay } from 'node:timers/promises';
import { chromium } from 'playwright-core';

if (process.platform !== 'win32' || !process.argv[2]) {
  throw new Error('Pass a built Windows desktop executable to this smoke test on Windows.');
}

async function localPort() {
  const server = createServer();
  return new Promise((resolvePort, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      server.close((error) => {
        if (error) reject(error);
        else if (address && typeof address !== 'string') resolvePort(address.port);
        else reject(new Error('Could not reserve a loopback test port.'));
      });
    });
  });
}

const root = await mkdtemp(join(tmpdir(), 'xenode-desktop-test-'));
const notesFile = join(root, 'app-notes.json');
const fixtureNote = JSON.stringify({ version: 1, apps: { 'Fixture Editor': ['Keep fixture notes on this machine.'] } });
await writeFile(notesFile, fixtureNote);
const dbFile = join(root, 'tasks.sqlite');
const fixture = JSON.parse(await readFile(new URL('../migration/fixtures/task-history.json', import.meta.url), 'utf8'));
const db = new DatabaseSync(dbFile);
try {
  db.exec(fixture.schema);
  for (const [table, sql] of [
    ['tasks', 'INSERT INTO tasks VALUES (?, ?, ?, ?, ?)'],
    ['notes', 'INSERT INTO notes VALUES (?, ?, ?, ?)'],
    ['history', 'INSERT INTO history VALUES (?, ?, ?, ?, ?, ?)'],
  ]) {
    const insert = db.prepare(sql);
    for (const row of fixture.rows[table]) insert.run(...row);
  }
} finally {
  db.close();
}
const originalDb = await readFile(dbFile);
const modelRequests = [];
const modelServer = createHttpServer(async (request, response) => {
  if (request.url !== '/v1/chat/completions' || request.method !== 'POST') {
    response.writeHead(404).end();
    return;
  }
  const chunks = [];
  for await (const chunk of request) chunks.push(chunk);
  modelRequests.push(JSON.parse(Buffer.concat(chunks).toString('utf8')));
  response.writeHead(200, { 'Content-Type': 'text/event-stream' });
  response.write('data: {"choices":[{"delta":{"content":"Offline "}}]}\n\n');
  await delay(80);
  response.end('data: {"choices":[{"delta":{"content":"fixture answer"},"finish_reason":"stop"}]}\n\ndata: [DONE]\n\n');
});
await new Promise((resolveListen, reject) => {
  modelServer.once('error', reject);
  modelServer.listen(0, '127.0.0.1', resolveListen);
});
const port = await localPort();
const debugUrl = `http://127.0.0.1:${port}`;
const app = spawn(resolve(process.argv[2]), {
  env: {
    ...process.env,
    XENODE_EASE_DATA_DIR: root,
    XENODE_EASE_DESKTOP_DATA_DIR: join(root, 'desktop'),
    XENODE_EASE_OFFICE: '',
    XENODE_EASE_GATE: '',
    XENODE_EASE_LOCAL_MODEL: 'synthetic-local-model',
    XENODE_EASE_LOCAL_MODEL_BASE_URL: `http://127.0.0.1:${modelServer.address().port}/v1`,
    WEBVIEW2_USER_DATA_FOLDER: join(root, 'webview'),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-debugging-address=127.0.0.1`,
  },
  stdio: 'ignore',
});
let launchError;
app.once('error', (error) => { launchError = error; });

async function waitForWebview() {
  for (let attempt = 0; attempt < 120; attempt += 1) {
    if (launchError) throw launchError;
    if (app.exitCode !== null) throw new Error(`Desktop exited on startup (${app.exitCode}).`);
    const ready = await fetch(`${debugUrl}/json/version`, { signal: AbortSignal.timeout(750) })
      .then((response) => response.ok, () => false);
    if (ready) return chromium.connectOverCDP(debugUrl);
    await delay(250);
  }
  throw new Error('The desktop webview did not open its local test endpoint.');
}

let browser;
try {
  browser = await waitForWebview();
  const context = browser.contexts()[0];
  assert.ok(context, 'The webview exposed its browser context');
  const page = context.pages()[0] ?? await context.waitForEvent('page', { timeout: 10_000 });
  page.setDefaultTimeout(10_000);
  const diagnostics = [];
  page.on('pageerror', (error) => diagnostics.push(error.message));
  page.on('console', (message) => { if (message.type() === 'error') diagnostics.push(message.text()); });
  try {
    await page.getByRole('textbox', { name: 'Ask Xenode Ease' }).waitFor();
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('combobox', { name: 'Appearance' }).selectOption('dark');
    assert.equal(await page.locator('html').getAttribute('data-look'), 'dark');
    await page.getByRole('combobox', { name: 'Color' }).selectOption('xenode');
    assert.equal(await page.locator('html').getAttribute('data-color'), 'xenode');
    await page.getByRole('button', { name: 'Open setup' }).click();
    await page.getByRole('heading', { name: 'Meet Xenode Ease' }).waitFor();
    await page.getByRole('button', { name: 'Get started' }).click();
    await page.getByRole('heading', { name: 'Choose your AI model' }).waitFor();
    await page.getByRole('button', { name: 'Continue' }).click();
    await page.getByRole('heading', { name: 'Try voice' }).waitFor();
    await page.getByRole('button', { name: 'Done' }).click();
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('button', { name: 'AI model', exact: true }).click();
    await page.getByRole('combobox', { name: 'Provider', exact: true }).selectOption('local');
    await page.getByRole('button', { name: 'Back to ask' }).click();
    await page.getByRole('textbox', { name: 'Ask Xenode Ease' }).fill('Synthetic model request');
    await page.getByRole('button', { name: 'Send request' }).click();
    await page.getByText('Offline fixture answer', { exact: true }).waitFor();
    assert.equal(modelRequests.length, 1);
    assert.equal(modelRequests[0].model, 'synthetic-local-model');
    assert.equal(modelRequests[0].messages.at(-1).content, 'Synthetic model request');
    if (process.env.XENODE_EASE_TEST_CAPTURE) {
      await page.screenshot({ path: process.env.XENODE_EASE_TEST_CAPTURE });
    }
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('button', { name: 'Plan', exact: true }).click();
    await page.getByText('The plan service is unavailable for this installation.').waitFor();
    await page.getByRole('heading', { name: 'Usage on this device' }).waitFor();
    await page.getByRole('button', { name: 'Safety', exact: true }).click();
    await page.locator('summary').filter({ hasText: 'Command preview' }).click();
    await page.getByRole('heading', { name: 'Command preview' }).waitFor();
    await page.getByLabel('Command lines').fill('press ctrl+t\nthis is prose');
    await page.getByRole('button', { name: 'Preview commands' }).click();
    await page.getByText('press ctrl+t', { exact: true }).waitFor();
    await page.getByText('No command recognized.', { exact: true }).waitFor();

    await page.getByRole('button', { name: 'Memory', exact: true }).click();
    await page.getByText('Keep fixture notes on this machine.', { exact: true }).waitFor();
    await page.getByLabel('App name').fill('A second app');
    await page.getByLabel('Note', { exact: true }).fill('A synthetic local note');
    await page.getByRole('button', { name: 'Add note' }).click();
    await page.getByText('A synthetic local note', { exact: true }).waitFor();
    await page.getByRole('button', { name: 'Remove notes for A second app' }).click();
    await page.getByRole('group', { name: 'Confirm removal' }).getByRole('button', { name: 'Remove', exact: true }).click();
    await page.getByText('A synthetic local note', { exact: true }).waitFor({ state: 'detached' });
    await page.getByRole('button', { name: 'Clear all' }).click();
    await page.getByRole('group', { name: 'Confirm removal' }).getByRole('button', { name: 'Remove', exact: true }).click();
    await page.getByText('No saved notes.', { exact: true }).waitFor();

    await page.getByRole('button', { name: 'Back to ask' }).click();
    await page.getByRole('button', { name: 'Task history', exact: true }).click();
    await page.getByLabel('Search tasks').fill('public sample');
    await page.getByRole('button', { name: /Review the public sample/ }).click();
    await page.getByText('No changes sent', { exact: true }).waitFor();

    assert.equal(await readFile(notesFile, 'utf8'), fixtureNote);
    assert.deepEqual(await readFile(dbFile), originalDb);
    assert.deepEqual(diagnostics, []);
    console.log('Windows desktop smoke passed: command bar, appearance, local model, Plan, preview, notes, and history.');
  } catch (error) {
    console.error('Desktop screen at failure:', await page.locator('body').innerText().catch(() => '(unavailable)'));
    console.error('Webview diagnostics:', diagnostics);
    throw error;
  }
} finally {
  if (browser) await browser.close().catch(() => {});
  if (app.exitCode === null) app.kill();
  modelServer.closeAllConnections();
  modelServer.close();
  await rm(root, { recursive: true, force: true, maxRetries: 5 }).catch(() => {});
}
