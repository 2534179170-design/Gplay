import { chromium } from 'playwright-core'
import { spawn, execFileSync } from 'node:child_process'
import { mkdirSync, copyFileSync, writeFileSync, existsSync, cpSync } from 'node:fs'
import { resolve, join } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import assert from 'node:assert/strict'
import { createServer } from 'node:net'
const root = resolve('.qa', String(Date.now()))
mkdirSync(root, { recursive: true })
let exe = join(root, 'Gplay.exe')
copyFileSync(join(process.env.CARGO_TARGET_DIR || 'src-tauri/target', 'release', 'Gplay.exe'), exe)
const socket = createServer()
await new Promise((r) => socket.listen(0, '127.0.0.1', r))
const port = socket.address().port
await new Promise((r) => socket.close(r))
const env = {
  ...process.env,
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
    '--remote-debugging-port=' + port + ' --remote-debugging-address=127.0.0.1',
  WEBVIEW2_USER_DATA_FOLDER: join(root, 'view'),
}
let app, browser, page
const api = (cmd, args = {}) =>
  page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args])
async function start() {
  app = spawn(exe, [], { cwd: root, windowsHide: true, env })
  let addr = 'http://127.0.0.1:' + port
  for (let i = 0; i < 90; i++) {
    if (app.exitCode !== null) throw new Error('启动失败 ' + app.exitCode)
    try {
      const pages = await (await fetch(addr + '/json/list')).json()
      if (pages.some((p) => p.url.includes('tauri.localhost'))) break
    } catch {}
    await delay(250)
  }
  browser = await chromium.connectOverCDP(addr)
  page = browser
    .contexts()[0]
    .pages()
    .find((p) => p.url().includes('tauri.localhost'))
  assert.ok(page)
  page.setDefaultTimeout(7000)
  page.on('pageerror', (e) => console.log('页面异常', e.message))
  await page.waitForSelector('.shell')
  await page.setViewportSize({ width: 1200, height: 780 })
}
async function stop() {
  if (page && !page.isClosed()) await api('action', { op: 'exit', id: 0, arg: '' }).catch(() => {})
  await browser?.close().catch(() => {})
  for (let i = 0; i < 20 && app.exitCode === null; i++) await delay(150)
  if (app.exitCode === null) app.kill()
}
const snap = async (name) => {
  await delay(350)
  await page.screenshot({ path: resolve('.qa', name + '.png') })
}
try {
  await start()
  await page.waitForSelector('.welcome')
  await snap('home')
  const base = () => page.locator('.shell').evaluate((e) => getComputedStyle(e).backgroundColor)
  const normal = await base()
  await page.locator('footer button').first().click()
  await page.getByText('松石青', { exact: true }).click()
  await snap('themes')
  assert.notEqual(await base(), normal)
  await page.getByText('取消', { exact: true }).click()
  assert.equal(await base(), normal)
  await page.locator('footer button').first().click()
  await page.locator('input[type=color]').fill('#281939')
  assert.equal(await base(), 'rgb(40, 25, 57)')
  await page.getByText('保存主题', { exact: true }).click()
  await page.waitForSelector('dialog', { state: 'hidden' })
  await page.setViewportSize({ width: 860, height: 600 })
  await snap('small')
  const folder = join(root, '样本', '星之梦')
  mkdirSync(folder, { recursive: true })
  const path = join(folder, 'Game.exe')
  const fixture = join(root, 'fixture.rs')
  writeFileSync(fixture, 'fn main(){std::thread::sleep(std::time::Duration::from_secs(7))}')
  execFileSync('rustc', [fixture, '-o', path], { windowsHide: true })
  writeFileSync(join(folder, 'config.exe'), '')
  const scan = await api('scan', { root: join(root, '样本') })
  assert.equal(scan.length, 1)
  assert.deepEqual(scan[0].paths, [path])
  const [id, created] = await api('import_game', { path })
  assert.ok(created)
  assert.deepEqual(await api('import_game', { path }), [id, false])
  await page.locator('.card').first().click()
  await page.waitForSelector('.hero')
  await page.waitForSelector('img.large', { timeout: 35000 })
  await snap('detail')
  const checkPoster = async () => {
    const img = await page.locator('img.large').evaluate((el) => ({
      ratio: el.clientWidth / el.clientHeight,
      real: el.naturalWidth / el.naturalHeight,
      height: el.clientHeight,
      fit: getComputedStyle(el).objectFit,
      bottom: el.getBoundingClientRect().bottom,
    }))
    console.log('封面布局', img)
    assert.ok(Math.abs(img.ratio - img.real) < 0.01 && img.fit === 'contain')
    assert.ok(img.bottom <= page.viewportSize().height)
    assert.ok(img.height > page.viewportSize().height * 0.65)
    await page.locator('.hero .primary').waitFor()
    const box = await page.locator('.hero .primary').boundingBox()
    assert.ok(box.y + box.height <= page.viewportSize().height)
  }
  await checkPoster()
  await page.setViewportSize({ width: 1200, height: 780 })
  await snap('dark')
  await checkPoster()
  await page.locator('.art-open').click()
  await page.waitForSelector('.cover-viewer[open]')
  await page.keyboard.press('Escape')
  await page.waitForSelector('.cover-viewer', { state: 'hidden' })
  await page.locator('.quick-theme').click()
  await page.getByText('纯白', { exact: true }).click()
  await snap('palette')
  await page.getByText('保存主题', { exact: true }).click()
  await page.waitForSelector('dialog', { state: 'hidden' })
  assert.equal(await base(), 'rgb(255, 255, 255)')
  await delay(4400)
  await snap('white')
  await checkPoster()
  await page.setViewportSize({ width: 860, height: 600 })
  await snap('compact')
  await page.getByText('纠正匹配', { exact: true }).click()
  await page.locator('dialog input').fill('planetarian')
  await page.locator('.source-picker button').last().click()
  const candidate = page.locator('.candidate').filter({ hasText: '小小的星之梦' }).first()
  await candidate.waitFor({ timeout: 30000 })
  await snap('sources')
  await candidate.click()
  await page.waitForFunction(
    () => document.querySelector('.score')?.textContent.includes('VNDB'),
    null,
    { timeout: 30000 },
  )
  await page.waitForSelector('img.large', { timeout: 15000 })
  const matched = (await api('library')).games[0]
  assert.equal(matched.subject, -34)
  assert.ok(matched.score > 0 && matched.score <= 10 && matched.summary && matched.cover)
  await page.locator('.controls button').last().click()
  await page.waitForFunction(
    async (last) => {
      const g = await window.__TAURI_INTERNALS__.invoke('library')
      return g.games[0].updated > last && g.games[0].subject === -34
    },
    matched.updated,
    { timeout: 30000 },
  )
  await page.locator('.hero .primary').click()
  await page.waitForSelector('.on')
  await page.locator('[title="切换收藏"]').click()
  await page.locator('[title="管理游戏"]').click()
  await page.getByText('新建分类').last().click()
  await page.locator('dialog input').fill('短篇')
  await page.getByText('创建', { exact: true }).click()
  await page.locator('.tags button').first().click()
  await page.getByText('完成', { exact: true }).click()
  await page.getByText('返回游戏库').click()
  await snap('library')
  await delay(8500)
  const g = (await api('library')).games[0]
  console.log({
    title: g.name,
    score: g.score,
    cover: !!g.cover,
    seconds: g.seconds,
    tags: g.tags,
    status: g.status,
  })
  assert.ok(g.name.includes('星之梦'))
  assert.ok(g.fav)
  assert.equal(g.status, 1)
  assert.equal(g.tags[0], '短篇')
  assert.ok(g.seconds >= 5 && g.seconds <= 8)
  await page.locator('[title="关闭到系统托盘"]').click()
  await delay(500)
  assert.equal(app.exitCode, null)
  const external = spawn(path, [], { cwd: folder, windowsHide: true })
  await delay(2400)
  const running = (await api('library')).games[0]
  assert.ok(running.running)
  const another = spawn(exe, [], { cwd: root, windowsHide: true })
  await delay(1800)
  assert.equal(another.exitCode, 0)
  await delay(5300)
  assert.equal(external.exitCode, 0)
  const before = (await api('library')).games[0]
  assert.ok(before.seconds > g.seconds)
  await page.locator('select[aria-label="游戏排序"]').selectOption({ label: '游戏名称' })
  await delay(500)
  await stop()
  const moved = join(root, '迁移后')
  mkdirSync(moved)
  cpSync(join(root, 'Data'), join(moved, 'Data'), { recursive: true })
  copyFileSync(exe, join(moved, 'Gplay.exe'))
  exe = join(moved, 'Gplay.exe')
  env.HTTPS_PROXY = 'http://127.0.0.1:1'
  env.NO_PROXY = 'localhost,127.0.0.1'
  await start()
  await page.waitForSelector('.card .poster img')
  assert.equal(await base(), 'rgb(255, 255, 255)')
  assert.equal(await page.locator('select[aria-label="游戏排序"]').inputValue(), '游戏名称')
  await page.locator('footer button').first().click()
  await page.getByText('恢复默认', { exact: true }).click()
  await page.getByText('保存主题', { exact: true }).click()
  await page.waitForSelector('dialog', { state: 'hidden' })
  assert.equal(await base(), normal)
  const saved = (await api('library')).games[0]
  assert.deepEqual(before, saved)
  await api('action', { op: 'refresh', id, arg: '' })
  for (let i = 0; i < 40 && (await api('library')).pending.length; i++) await delay(500)
  const offline = (await api('library')).games[0]
  assert.ok(offline.hint)
  assert.equal(offline.updated, saved.updated)
  assert.equal(offline.cover, saved.cover)
  const relocated = join(root, '新路径.exe')
  copyFileSync(path, relocated)
  await api('action', { op: 'path', id, arg: relocated })
  const rebound = (await api('library')).games[0]
  assert.equal(rebound.path, relocated)
  assert.equal(rebound.target, relocated)
  assert.equal(rebound.seconds, before.seconds)
  assert.ok(rebound.fav)
  await api('action', { op: 'removeTag', id: 0, arg: '短篇' })
  assert.equal((await api('library')).games[0].tags.length, 0)
  await api('action', { op: 'remove', id, arg: '' })
  assert.ok(existsSync(path))
  assert.equal((await api('library')).games.length, 0)
  console.log('桌面版复测通过')
} finally {
  await stop()
}
