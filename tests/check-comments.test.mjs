import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import test from 'node:test'
import {
  APP_ROOT,
  RATCHET_PATH,
  analyzeFile,
  evaluateRatchet,
  isAllowedComment,
  isExcludedPath,
  readRatchet,
  stripComments,
  tightenRatchet,
} from '../tools/check-comments.mjs'

test('ignores URLs in strings, CSS url(), and JavaScript regex literals', () => {
  const js = [
    'const u = "https://getexo.app/help"',
    'const words = /\w+\/\w+/i',
    'const rep = value.replace(/foo\/bar/g, "baz//qux")',
  ].join('\n')
  assert.equal(analyzeFile(js, 'a.js').commentLineCount, 0)

  const css = [
    '.hero { background: url(https://getexo.app/bg.png); }',
    '.note::before { content: "/* literal */"; }',
  ].join('\n')
  assert.equal(analyzeFile(css, 'a.css').commentLineCount, 0)
})

test('ignores C# verbatim, raw, and interpolated strings', () => {
  const cs = [
    'var path = @"C:\\Users\\a//b /* c */";',
    'var raw = """',
    '  // inside raw string',
    '  /* still raw */',
    '""";',
    'var interp = $"url: https://{host}/v1 // ok";',
  ].join('\n')
  assert.equal(analyzeFile(cs, 'A.cs').commentLineCount, 0)
})

test('detects PowerShell comments outside strings', () => {
  const ps = [
    '$u = "https://getexo.app/#anchor"',
    'Write-Output $u # inline ps comment',
    '<#',
    'block',
    '#>',
  ].join('\n')
  const info = analyzeFile(ps, 'a.ps1')
  assert.ok(info.commentLineCount >= 2, 'expected at least two PowerShell comment lines, got ' + info.commentLineCount)
  assert.equal(analyzeFile(stripComments(ps, 'a.ps1'), 'a.ps1').commentLineCount, 0)
})

test('allows machine directives and license headers only', () => {
  assert.equal(isAllowedComment('// Generated from Protocol.cs.', 1), true)
  assert.equal(isAllowedComment('// SPDX-License-Identifier: MIT', 1), true)
  assert.equal(isAllowedComment('#!/usr/bin/env node', 1), true)
  assert.equal(isAllowedComment('#!/usr/bin/env node', 3), false)
  assert.equal(isAllowedComment('// Regular prose explanation', 4), false)
})

test('strips prose comments while preserving regexes and empty catches', () => {
  const src = [
    '// file header',
    'const RE = /[a-z]:\/\//i,',
    '  VAL = 2',
    'try { doWork() } catch { /* pointer gone */ }',
  ].join('\n')
  const stripped = stripComments(src, 'wire.js')
  assert.equal(analyzeFile(stripped, 'wire.js').commentLineCount, 0)
  assert.match(stripped, /catch \{\}/)
  assert.doesNotMatch(stripped, /file header/)
})

test('excludes build output and vendored trees', () => {
  assert.equal(isExcludedPath('native-ui/target/debug/x.js'), true)
  assert.equal(isExcludedPath('out/app.js'), true)
  assert.equal(isExcludedPath('tests/look.test.mjs'), false)
})

test('enforces strict ratchet semantics', () => {
  assert.equal(evaluateRatchet({ 'a.ts': 4 }, { 'a.ts': 4 }).ok, true)

  const newFile = evaluateRatchet({ 'a.ts': 4, 'b.ts': 1 }, { 'a.ts': 4 })
  assert.equal(newFile.ok, false)
  assert.equal(newFile.unbaselined[0].rel, 'b.ts')

  const grown = evaluateRatchet({ 'a.ts': 6 }, { 'a.ts': 4 })
  assert.equal(grown.ok, false)
  assert.equal(grown.increased[0].rel, 'a.ts')

  const shrunk = evaluateRatchet({ 'a.ts': 2 }, { 'a.ts': 4 })
  assert.equal(shrunk.ok, false)
  assert.equal(shrunk.stale[0].rel, 'a.ts')

  const removed = evaluateRatchet({}, { 'gone.ts': 3 }, new Set())
  assert.equal(removed.ok, true)
  assert.equal(removed.removed[0].rel, 'gone.ts')

  const tightened = tightenRatchet({ 'a.ts': 2, 'b.ts': 5, 'new.ts': 1 }, { 'a.ts': 4, 'b.ts': 3 })
  assert.equal(tightened.ok, false)
  assert.deepEqual(tightened.next, { 'a.ts': 2, 'b.ts': 3 })
})

test('the repository ratchet is valid and every baseline names a real file', () => {
  assert.ok(fs.existsSync(RATCHET_PATH), 'tools/comments-ratchet.json is missing')
  const ratchet = readRatchet()
  const entries = Object.entries(ratchet.files)
  assert.ok(entries.length > 0)
  for (const [rel, baseline] of entries) {
    assert.equal(typeof rel, 'string')
    assert.ok(rel.length > 0 && !rel.includes('\\'), 'baseline key is not a clean relative path: ' + rel)
    assert.ok(Number.isInteger(baseline) && baseline >= 0, 'bad baseline for ' + rel)
    assert.ok(fs.existsSync(path.join(APP_ROOT, rel)), 'baseline names a missing file: ' + rel)
  }
  const dead = ['account-offer', 'airing-card', 'amoled-adaptive-glass', 'keyboard', 'look-and-banner', 'page-scripts', 'player-clock', 'player-idle', 'tracks']
  for (const name of dead) {
    assert.equal(Object.hasOwn(ratchet.files, 'tests/' + name + '.test.mjs'), false)
  }
})

test('runs from the CLI and fails on no prose comments in a clean file', () => {
  const fixture = path.join(APP_ROOT, 'tests', '__comments-fixture__.mjs')
  fs.writeFileSync(fixture, '// prose to reject\nexport const x = 1\n', 'utf8')
  try {
    const info = analyzeFile(fs.readFileSync(fixture, 'utf8'), 'tests/__comments-fixture__.mjs')
    assert.equal(info.commentLineCount, 1)
    assert.equal(evaluateRatchet({ 'tests/__comments-fixture__.mjs': 1 }, {}).ok, false)
  } finally {
    fs.rmSync(fixture, { force: true })
  }
})
