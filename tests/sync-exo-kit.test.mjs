import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import {
  APP_ROOT,
  EXTRA_LINES,
  GENERATED,
  KIT,
  LINE_EDITS,
  LOCAL_ONLY,
  VERBATIM_FILES,
  checkDeclarations,
  compareKit,
} from '../tools/sync-exo-kit.mjs'

const TOOL = path.join(APP_ROOT, 'tools', 'sync-exo-kit.mjs')

const normalize = (text) => text.replaceAll('\r\n', '\n')

function fakeUpstream() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'exo-kit-sync-'))
  const app = path.join(root, 'apps', 'launcher')
  fs.cpSync(path.join(APP_ROOT, KIT), path.join(app, KIT), { recursive: true })
  for (const rel of LOCAL_ONLY) fs.rmSync(path.join(app, rel), { force: true })
  for (const [rel, lines] of Object.entries(EXTRA_LINES)) {
    const file = path.join(app, rel)
    const kept = normalize(fs.readFileSync(file, 'utf8'))
      .split('\n')
      .filter((line) => !lines.includes(line.trim()))
      .join('\n')
    fs.writeFileSync(file, kept)
  }
  for (const rel of Object.keys(GENERATED)) {
    const file = path.join(app, rel)
    const kept = normalize(fs.readFileSync(file, 'utf8'))
      .split('\n')
      .filter((line) => !GENERATED[rel].test(line))
      .join('\n')
    fs.writeFileSync(file, kept)
  }
  for (const [rel, edits] of Object.entries(LINE_EDITS)) {
    const file = path.join(app, rel)
    let text = normalize(fs.readFileSync(file, 'utf8'))
    for (const edit of edits) text = text.split(edit.local).join(edit.upstream)
    fs.writeFileSync(file, text)
  }
  for (const file of VERBATIM_FILES) {
    fs.mkdirSync(path.dirname(path.join(root, file.upstream)), { recursive: true })
    fs.copyFileSync(path.join(APP_ROOT, file.local), path.join(root, file.upstream))
  }
  return root
}

test('every declared addition exists in this checkout', () => {
  assert.deepEqual(checkDeclarations(), [])
})

test('the tool reports the declared additions when it is given no checkout', () => {
  const out = execFileSync(process.execPath, [TOOL], { cwd: APP_ROOT, encoding: 'utf8' })
  assert.match(out, /exo-kit additions declared: 13 local files/)
  for (const rel of LOCAL_ONLY) assert.match(out, new RegExp(rel.replaceAll('/', '\\/')))
})

test('a checkout that holds exactly the declared upstream compares clean', () => {
  const root = fakeUpstream()
  const result = compareKit(root)
  assert.deepEqual(result.drift, [])
  const out = execFileSync(process.execPath, [TOOL, root], { cwd: APP_ROOT, encoding: 'utf8' })
  assert.match(out, /0 differences outside the declared additions/)
})

test('one edited byte in the upstream kit is drift and exits 1', () => {
  const root = fakeUpstream()
  const file = path.join(root, 'apps', 'launcher', KIT, 'src', 'tokens.rs')
  fs.appendFileSync(file, '\n')
  let failed = null
  try {
    execFileSync(process.execPath, [TOOL, root], { cwd: APP_ROOT, encoding: 'utf8', stdio: 'pipe' })
  } catch (error) {
    failed = error
  }
  assert.ok(failed, 'the tool must exit 1 on drift')
  assert.equal(failed.status, 1)
  assert.match(String(failed.stderr), /tokens\.rs: differs from the upstream kit/)
})

test('an upstream file this checkout does not hold is drift', () => {
  const root = fakeUpstream()
  fs.writeFileSync(path.join(root, 'apps', 'launcher', KIT, 'src', 'not_held.rs'), 'pub fn x() {}\n')
  const result = compareKit(root)
  assert.equal(result.drift.length, 1)
  assert.match(result.drift[0], /not_held\.rs: missing here; the upstream kit has it/)
})

test('every declared line edit is present here', () => {
  for (const [rel, edits] of Object.entries(LINE_EDITS)) {
    const text = normalize(fs.readFileSync(path.join(APP_ROOT, rel), 'utf8'))
    for (const edit of edits) assert.ok(text.includes(edit.local), rel + ': ' + edit.why)
  }
})

test('a declared glyph has to be drawn in both sizes', () => {
  assert.ok(LOCAL_ONLY.includes(KIT + '/assets/icons/16/tv.svg'))
  assert.ok(LOCAL_ONLY.includes(KIT + '/assets/icons/tv-fill.svg'))
  assert.ok(fs.existsSync(path.join(APP_ROOT, KIT, 'assets/icons/16/fullscreen-exit-fill.svg')))
})

test('a path that is not a Launcher checkout is refused', () => {
  assert.throws(() => compareKit(fileURLToPath(new URL('.', import.meta.url))), /not an Exo Launcher checkout/)
})
