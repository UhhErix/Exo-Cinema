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
  GENERATED_ENTRIES,
  KIT,
  LINE_EDITS,
  LOCAL_ONLY,
  VERBATIM_DIRS,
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
  for (const dir of VERBATIM_DIRS) fs.cpSync(path.join(APP_ROOT, dir.local), path.join(root, dir.upstream), { recursive: true })
  return root
}

function copiedCheckout() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'exo-kit-sync-local-'))
  const copy = (rel) => {
    const target = path.join(root, rel)
    fs.mkdirSync(path.dirname(target), { recursive: true })
    fs.copyFileSync(path.join(APP_ROOT, rel), target)
  }
  for (const rel of LOCAL_ONLY) copy(rel)
  for (const rel of Object.keys(EXTRA_LINES)) copy(rel)
  for (const rel of Object.keys(LINE_EDITS)) copy(rel)
  for (const rel of Object.keys(GENERATED)) copy(rel)
  for (const file of VERBATIM_FILES) copy(file.local)
  for (const dir of VERBATIM_DIRS) fs.cpSync(path.join(APP_ROOT, dir.local), path.join(root, dir.local), { recursive: true })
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

test('the launcher app directory compares clean like the repo root', () => {
  const root = fakeUpstream()
  const repoResult = compareKit(root)
  const appResult = compareKit(path.join(root, 'apps', 'launcher'))
  assert.deepEqual(appResult.drift, [])
  assert.deepEqual(appResult.drift, repoResult.drift)
  assert.equal(appResult.checked, repoResult.checked)
  assert.equal(appResult.upstreamKit, repoResult.upstreamKit)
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

test('deleting the glyph lines from a copied kit fails the declarations check', () => {
  const root = copiedCheckout()
  assert.deepEqual(checkDeclarations(root), [])
  for (const rel of Object.keys(GENERATED)) {
    const file = path.join(root, rel)
    const kept = normalize(fs.readFileSync(file, 'utf8'))
      .split('\n')
      .filter((line) => !GENERATED[rel].test(line))
      .join('\n')
    fs.writeFileSync(file, kept)
  }
  const problems = checkDeclarations(root)
  for (const needles of Object.values(GENERATED_ENTRIES)) {
    for (const needle of needles) {
      assert.ok(problems.some((problem) => problem.includes(needle)), root + ': no problem names ' + needle)
    }
  }
  assert.ok(problems.some((problem) => problem.includes('icon_fn!(icon_tv')), problems.join('\n'))
  assert.ok(problems.some((problem) => problem.includes('icon_fn!(icon_fullscreen_exit')), problems.join('\n'))
})

test('a vanished upstream line edit target is reported by name', () => {
  const root = fakeUpstream()
  const rel = KIT + '/src/material.rs'
  const file = path.join(root, 'apps', 'launcher', rel)
  const target = normalize(fs.readFileSync(file, 'utf8')).split('\n').map((line) => line.trim()).find((line) => line.startsWith('pub fn '))
  const edit = { why: 'declared for this test', upstream: target, local: target }
  LINE_EDITS[rel] = [edit]
  try {
    fs.writeFileSync(file, normalize(fs.readFileSync(file, 'utf8')).split(edit.upstream).join('pub fn renamed() {}'))
    const result = compareKit(root)
    assert.ok(result.drift.some((entry) => entry.includes(edit.upstream)), result.drift.join('\n'))
    assert.ok(result.drift.some((entry) => entry.includes(edit.why)), result.drift.join('\n'))
  } finally {
    delete LINE_EDITS[rel]
  }
})

test('deleting a declared Cinema concept line fails the declarations check', () => {
  const root = copiedCheckout()
  const concepts = path.join(root, KIT, 'assets', 'icons', 'concepts.json')
  const stripped = normalize(fs.readFileSync(concepts, 'utf8'))
    .split('\n')
    .filter((line) => line.trim() !== '"tv": "tv",')
    .join('\n')
  fs.writeFileSync(concepts, stripped)
  const problems = checkDeclarations(root)
  assert.ok(
    problems.some((problem) => problem.includes('concepts.json') && problem.includes('"tv": "tv",')),
    problems.join('\n'),
  )
})
