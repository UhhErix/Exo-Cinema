import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const read = (rel) => fs.readFileSync(path.join(ROOT, rel), 'utf8')
const contract = JSON.parse(read('contracts/cinema-host-v1.json'))

const docs = [
  'docs/BUILDING.md',
  'docs/HELP.md',
  'README.md',
  'PRIVACY.md',
  'SECURITY.md',
  'THIRD_PARTY_NOTICES.md',
]

function opNames(group) {
  const names = []
  for (const [name, spec] of Object.entries(group.ops ?? {})) {
    names.push(name)
    for (const alias of spec.aliases ?? []) names.push(alias)
  }
  return names
}

test('the contract is valid JSON with its schema identity and version', () => {
  assert.equal(contract.$schema, 'https://json-schema.org/draft/2020-12/schema')
  assert.equal(contract.$id, 'https://getexo.app/schemas/cinema-host-v1.json')
  assert.equal(contract.version, 1)
  assert.match(contract.title, /Rune Native UI IPC Contract/)
})

test('the transport is the named pipe with length-prefixed JSON frames', () => {
  assert.equal(contract.transport.kind, 'windows-named-pipe')
  assert.equal(contract.transport.framing, 'u32-le-length-prefix + utf8-json')
  assert.ok(Number.isInteger(contract.transport.maxFrameBytes) && contract.transport.maxFrameBytes > 0)
  assert.match(contract.transport.security, /current-user/)
})

test('no network egress is allowed from the native UI', () => {
  assert.equal(contract.privacy.rustNetworkEgressAllowed, false)
  assert.match(contract.privacy.mediaDelivery, /host-egress/)
})

test('every host op has a unique name and aliases, args, and returns', () => {
  for (const groupName of ['jf', 'app']) {
    const group = contract.uiToHost.messages[groupName]
    assert.ok(group, 'missing op group ' + groupName)
    const names = opNames(group)
    assert.equal(new Set(names).size, names.length, 'duplicate op or alias in ' + groupName)
    for (const [name, spec] of Object.entries(group.ops)) {
      assert.equal(typeof spec.args, 'object', name + ' has no args object')
      assert.equal(typeof spec.returns, 'string', name + ' has no returns string')
      assert.ok(spec.returns.length > 0, name + ' has empty returns')
      for (const alias of spec.aliases ?? []) {
        assert.match(alias, /^[a-z0-9-]+$/, 'bad alias ' + alias + ' on ' + name)
      }
    }
  }
})

test('messages carry a cmd discriminator envelope', () => {
  const messages = contract.uiToHost.messages
  for (const required of ['ready', 'viewport', 'heartbeat', 'seek', 'glass', 'jf', 'app']) {
    assert.ok(messages[required], 'missing message ' + required)
  }
  assert.ok(messages.ready.fields.hwnd)
  assert.equal(contract.uiToHost.envelope.required[0], 'cmd')
})

test('sync-put, hello tuning and the host messages match the wire types', () => {
  const syncPut = contract.uiToHost.messages['sync-put'].fields
  assert.ok(syncPut.syncType, 'sync-put primary field is syncType')
  assert.equal(syncPut.type, undefined, 'the UI sends no type field on sync-put')
  assert.match(syncPut.itemType, /alias of syncType/)
  const tuning = contract.hostToUi.messages.hello.fields.tuning
  assert.match(tuning, /\{ gpu: string, vendor: string \}/)
  assert.match(tuning, /string\?/)
  assert.equal(contract.hostToUi.messages['watch-synced'], undefined, 'no host sends watch-synced')
})

test('the Jellyfin-only op set is present', () => {
  const ops = Object.keys(contract.uiToHost.messages.jf.ops)
  for (const op of ['rows', 'search', 'catalog', 'meta', 'sources', 'play', 'progress', 'art-fetch']) {
    assert.ok(ops.includes(op), 'missing Jellyfin op ' + op)
  }
  for (const forbidden of ['addon', 'manifest', 'metadata']) {
    assert.ok(!ops.includes(forbidden), 'stale op ' + forbidden)
  }
})

test('no source path in the docs or build scripts still points at wwwroot', () => {
  const stale = /src[\\/]ExoCinema[\\/]wwwroot/i
  for (const rel of docs) {
    assert.doesNotMatch(read(rel), stale, rel + ' still names src/ExoCinema/wwwroot')
  }
  const build = read('tools/Build-Release.ps1')
  assert.doesNotMatch(build, stale, 'tools/Build-Release.ps1 still names src/ExoCinema/wwwroot')
  assert.doesNotMatch(build, /whatsNewCandidates[^)]*wwwroot/si, 'Build-Release.ps1 still falls back to a wwwroot whats-new')
  assert.doesNotMatch(read('src/ExoCinema/ExoCinema.csproj'), /wwwroot/i, 'ExoCinema.csproj still bundles wwwroot')
})

test('the README headlines the player dock and the four current Settings pages', () => {
  const readme = read('README.md')
  assert.doesNotMatch(readme, /Liquid Glass/i)
  assert.match(readme, /player dock/i)
  const settings = readme.split('## Settings')[1]?.split('## How it works')[0] ?? ''
  assert.match(settings, /\*\*General:\*\*/)
  assert.match(settings, /\*\*Playback:\*\*/)
  assert.match(settings, /\*\*Server:\*\*/)
  assert.match(settings, /\*\*About and privacy:\*\*/)
  assert.match(settings, /Artwork cache/)
  assert.doesNotMatch(settings, /\*\*Storage:\*\*/)
  assert.doesNotMatch(settings, /\*\*Jellyfin:\*\*/)
})

test('the docs describe the native Rust Rune interface, not a WebView2 page', () => {
  const build = read('docs/BUILDING.md')
  assert.match(build, /native-ui/)
  assert.match(build, /exo-cinema-ui/)
  assert.doesNotMatch(build, /one WebView2 page/i)
  assert.match(read('README.md'), /Native Rust Rune|native Rust Rune/i)
})

test('RELEASES.md names the current beta asset, never the 1.6.0 installer', () => {
  const version = read('VERSION').trim()
  const releases = read('RELEASES.md')
  assert.doesNotMatch(releases, /ExoCinema-1\.6\.0-Setup\.exe/)
  assert.doesNotMatch(releases, /b2b53cad308f54f7fecba4853366cf64b8341065cb86f25e4a4762f4b035aa3f/)
  assert.doesNotMatch(releases, /58,708,506/)
  const row = releases.split(/\r?\n/).find((line) => line.startsWith('| Exo Cinema |'))
  assert.ok(row, 'RELEASES.md has no Exo Cinema row')
  const cells = row.split('|').map((cell) => cell.trim())
  assert.equal(cells[2], version)
  assert.equal(cells[3], '`ExoCinema-Setup.exe`')
  const pending = cells[4] === 'not built yet' && cells[5] === 'not built yet'
  const built = /^[\d,]+$/.test(cells[4]) && /^`[0-9a-f]{64}`$/.test(cells[5])
  assert.ok(pending || built, 'RELEASES.md row must be pending or carry a real size and hash: ' + row)
  const build = read('tools/Build-Release.ps1')
  assert.match(build, /\$name = if \(\$TestRoot\) \{ 'ExoCinema-Setup-test\.exe' \} else \{ 'ExoCinema-Setup\.exe' \}/)
  assert.match(build, /if \(-not \$TestRoot\) \{[^}]*Update-Releases\.ps1[^}]*RELEASES\.md/s)
})

