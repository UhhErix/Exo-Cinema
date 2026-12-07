import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

export const APP_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
export const KIT = 'native-ui/crates/exo-kit'
export const UPSTREAM_KIT = 'apps/launcher/native-ui/crates/exo-kit'

export const LOCAL_ONLY = [
  KIT + '/UPSTREAM.md',
  KIT + '/src/brand.rs',
  KIT + '/assets/brand/logo.png',
  KIT + '/assets/brand/logo.svg',
  KIT + '/assets/brand/mark.svg',
  KIT + '/assets/icons/tv.svg',
  KIT + '/assets/icons/tv-fill.svg',
  KIT + '/assets/icons/16/tv.svg',
  KIT + '/assets/icons/16/tv-fill.svg',
  KIT + '/assets/icons/fullscreen-exit.svg',
  KIT + '/assets/icons/fullscreen-exit-fill.svg',
  KIT + '/assets/icons/16/fullscreen-exit.svg',
  KIT + '/assets/icons/16/fullscreen-exit-fill.svg',
]

export const EXTRA_LINES = {
  [KIT + '/src/lib.rs']: ['pub mod brand;'],
  [KIT + '/src/icons.rs']: ['pub use crate::brand::*;'],
}

export const EXTRA_LINE_HELP = {
  [KIT + '/src/lib.rs']: 'the module that holds Cinema\'s mark',
  [KIT + '/src/icons.rs']: 'the export that puts Cinema\'s mark beside the kit\'s glyph functions',
}

export const GENERATED = {
  [KIT + '/src/icons/generated.rs']: /ICON_EXO_(TV|FULLSCREEN_EXIT)_|icon_(tv|fullscreen_exit)\w*|^\/\/ Generated from /,
  [KIT + '/src/icons/sources.rs']: /\/(tv|tv-fill|fullscreen-exit|fullscreen-exit-fill)\.svg"|^\/\/ Generated from |^pub const GENERATED_FNV/,
}

export const LINE_EDITS = {
  [KIT + '/src/kit_proof.rs']: [
    {
      why: 'one type alias instead of a repeated boxed closure type (clippy::type_complexity)',
      upstream: 'struct ToggleStack {',
      local: 'type Warp = Box<dyn Fn([f32; 3]) -> [f32; 3]>;\n\nstruct ToggleStack {',
    },
    {
      why: 'the same array type through the alias',
      upstream: "    on: [(&'static str, Box<dyn Fn([f32; 3]) -> [f32; 3]>); 3],",
      local: "    on: [(&'static str, Warp); 3],",
    },
    {
      why: 'no deref of an immutable reference (clippy::borrow_deref_ref)',
      upstream: '.contains(&&*e.role)',
      local: '.contains(&e.role)',
    },
  ],
  [KIT + '/src/material.rs']: [
    {
      why: "the sibling crate that draws with the kit is Cinema's, not the Launcher's",
      upstream: 'for dir in [kit.join("src"), kit.join("../exo-ui/src")] {',
      local: 'for dir in [kit.join("src"), kit.join("../exo-cinema-ui/src")] {',
    },
    {
      why: "Cinema's own call sites are far fewer than the Launcher's, so the scanner's floor is lower",
      upstream: 'assert!(seen > 50, "found {seen} material() calls");',
      local: 'assert!(seen > 25, "found {seen} material() calls");',
    },
  ],
}

export const VERBATIM_FILES = [
  { local: 'native-ui/tests_common/proptest_harness.rs', upstream: 'apps/launcher/native-ui/tests_common/proptest_harness.rs' },
  { local: 'tools/gen-icons.mjs', upstream: 'apps/launcher/tools/gen-icons.mjs' },
  { local: 'tools/icons/geometry.mjs', upstream: 'apps/launcher/tools/icons/geometry.mjs' },
  { local: 'tools/icons/verify.mjs', upstream: 'apps/launcher/tools/icons/verify.mjs' },
]

const normalize = (text) => text.replaceAll('\r\n', '\n')

function readText(file) {
  return normalize(fs.readFileSync(file, 'utf8'))
}

function walk(dir) {
  const found = []
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const next = path.join(dir, entry.name)
    if (entry.isDirectory()) found.push(...walk(next))
    else found.push(next)
  }
  return found
}

const posix = (root, file) => path.relative(root, file).replaceAll('\\', '/')

export function resolveUpstream(input) {
  const root = path.resolve(input)
  if (fs.existsSync(path.join(root, UPSTREAM_KIT))) return { appRoot: root, repoRoot: path.dirname(path.dirname(root)) }
  if (fs.existsSync(path.join(root, 'native-ui/crates/exo-kit'))) return { appRoot: root, repoRoot: path.dirname(path.dirname(root)) }
  throw new Error(root + ' is not an Exo Launcher checkout: no ' + UPSTREAM_KIT)
}

function stripDeclared(rel, text, problems) {
  const declared = EXTRA_LINES[rel]
  if (!declared) return text
  let out = text
  for (const line of declared) {
    const trimmed = line.trim()
    const lines = out.split('\n')
    const at = lines.findIndex((one) => one.trim() === trimmed)
    if (at < 0) {
      problems.push(rel + ': the declared local line "' + trimmed + '" is missing')
      return out
    }
    lines.splice(at, 1)
    out = lines.join('\n')
  }
  return out
}

function applyLineEdits(rel, text) {
  let out = text
  for (const edit of LINE_EDITS[rel] ?? []) {
    if (!out.includes(edit.upstream)) continue
    out = out.split(edit.upstream).join(edit.local)
  }
  return out
}

export function compareKit(upstreamInput) {
  const { appRoot } = resolveUpstream(upstreamInput)
  const upstreamKit = path.join(appRoot, UPSTREAM_KIT)
  const localKit = path.join(APP_ROOT, KIT)
  const localOnly = new Set(LOCAL_ONLY)
  const drift = []
  let checked = 0

  const upstreamFiles = new Set(walk(upstreamKit).map((file) => posix(upstreamKit, file)))
  for (const rel of [...upstreamFiles].sort()) {
    const local = KIT + '/' + rel
    if (localOnly.has(local)) {
      drift.push(local + ': declared local-only, but the upstream kit has it too')
      continue
    }
    const localFile = path.join(localKit, rel)
    if (!fs.existsSync(localFile)) {
      drift.push(local + ': missing here; the upstream kit has it')
      continue
    }
    checked++
    const localText = stripDeclared(local, readText(localFile), drift)
    const upstreamText = applyLineEdits(local, readText(path.join(upstreamKit, rel)))
    const generated = GENERATED[local]
    if (generated) {
      const kept = (text) => text.split('\n').filter((line) => !generated.test(line)).join('\n')
      if (kept(localText) !== kept(upstreamText)) drift.push(local + ': differs from the upstream kit outside the declared glyphs')
      continue
    }
    if (localText !== upstreamText) drift.push(local + ': differs from the upstream kit')
  }

  for (const rel of walk(localKit).map((file) => posix(localKit, file)).sort()) {
    const local = KIT + '/' + rel
    if (upstreamFiles.has(rel) || localOnly.has(local)) continue
    drift.push(local + ': not in the upstream kit and not a declared addition')
  }

  for (const file of VERBATIM_FILES) {
    const localFile = path.join(APP_ROOT, file.local)
    const upstreamFile = path.join(appRoot, file.upstream)
    if (!fs.existsSync(localFile)) {
      drift.push(file.local + ': missing here')
      continue
    }
    if (!fs.existsSync(upstreamFile)) {
      drift.push(file.local + ': the upstream checkout has no ' + file.upstream)
      continue
    }
    checked++
    if (readText(localFile) !== readText(upstreamFile)) drift.push(file.local + ': differs from ' + file.upstream)
  }

  return { drift, checked, upstreamKit }
}

export function checkDeclarations(root = APP_ROOT) {
  const problems = []
  for (const rel of LOCAL_ONLY) {
    if (!fs.existsSync(path.join(root, rel))) problems.push(rel + ': declared addition is missing')
  }
  for (const rel of Object.keys(EXTRA_LINES)) {
    if (!fs.existsSync(path.join(root, rel))) problems.push(rel + ': declared addition is missing')
    else {
      const text = readText(path.join(root, rel))
      for (const line of EXTRA_LINES[rel]) {
        if (!text.split('\n').some((one) => one.trim() === line.trim())) problems.push(rel + ': the declared line "' + line + '" is missing')
      }
    }
  }
  for (const [rel, edits] of Object.entries(LINE_EDITS)) {
    const file = path.join(root, rel)
    if (!fs.existsSync(file)) {
      problems.push(rel + ': declared edit target is missing')
      continue
    }
    const text = readText(file)
    for (const edit of edits) {
      if (!text.includes(edit.local)) problems.push(rel + ': the declared edit is missing: ' + edit.why)
    }
  }
  for (const file of VERBATIM_FILES) {
    if (!fs.existsSync(path.join(root, file.local))) problems.push(file.local + ': declared file is missing')
  }
  return problems
}

function run() {
  const target = process.argv[2]
  if (!target) {
    const problems = checkDeclarations()
    for (const problem of problems) console.error(problem)
    const count = LOCAL_ONLY.length + Object.values(EXTRA_LINES).flat().length + Object.keys(GENERATED).length + Object.values(LINE_EDITS).flat().length + VERBATIM_FILES.length
    console.log('exo-kit additions declared: ' + LOCAL_ONLY.length + ' local files, ' + Object.keys(EXTRA_LINES).length + ' files with one added line each, ' + Object.keys(GENERATED).length + ' generated files, ' + Object.values(LINE_EDITS).flat().length + ' line edits, ' + VERBATIM_FILES.length + ' files taken verbatim (' + count + ' declarations)')
    for (const rel of LOCAL_ONLY) console.log('  ' + rel)
    for (const [rel, lines] of Object.entries(EXTRA_LINES)) for (const line of lines) console.log('  ' + rel + ': ' + line)
    process.exit(problems.length ? 1 : 0)
  }
  const { drift, checked } = compareKit(target)
  for (const entry of drift) console.error(entry)
  console.log('exo-kit compared against ' + target + ': ' + checked + ' files checked, ' + drift.length + ' differences outside the declared additions')
  process.exit(drift.length ? 1 : 0)
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) run()
