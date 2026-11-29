import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'

const rootUrl = new URL('../', import.meta.url)
const read = (rel) => readFileSync(new URL(rel, rootUrl), 'utf8').replace(/\r\n/g, '\n')

function srgbChannel(u8) {
  const s = u8 / 255
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4
}

function luma(hex) {
  const n = parseInt(hex.replace('#', ''), 16)
  return 0.2126 * srgbChannel((n >> 16) & 255) + 0.7152 * srgbChannel((n >> 8) & 255) + 0.0722 * srgbChannel(n & 255)
}

function contrast(a, b) {
  const hi = Math.max(luma(a), luma(b))
  const lo = Math.min(luma(a), luma(b))
  return (hi + 0.05) / (lo + 0.05)
}

function cssVar(css, name) {
  const m = css.match(new RegExp(`${name}:\\s*([^;]+);`))
  assert.ok(m, `missing CSS token ${name}`)
  return m[1].trim()
}

test('True #000000 AMOLED Obsidian Void palette, halation-free ink, accents, and WCAG contrast', () => {
  const glass = read('src/ExoCinema/wwwroot/glass.css')
  const voidBlock = glass.slice(glass.indexOf(':root {'), glass.indexOf(':root[data-exo-theme="light"]'))

  for (const surface of [
    '--color-bg',
    '--color-surface',
    '--color-card',
    '--color-elevated',
    '--exo-fill',
    '--exo-float',
    '--exo-tile',
    '--exo-solid-fill',
    '--exo-solid-panel',
    '--glassy-still',
    '--glassy-still-panel',
    '--glassy-still-control',
  ]) {
    assert.equal(cssVar(voidBlock, surface), '#000000', `${surface} must be pure #000000`)
  }

  const fg = cssVar(voidBlock, '--color-fg')
  const secondary = cssVar(voidBlock, '--color-secondary')
  const muted = cssVar(voidBlock, '--color-muted')
  const faint = cssVar(voidBlock, '--color-faint')
  const accent = cssVar(voidBlock, '--color-accent')
  const good = cssVar(voidBlock, '--color-good')
  const bad = cssVar(voidBlock, '--color-bad')
  const warn = cssVar(voidBlock, '--color-warn')

  assert.equal(fg, '#f2f3f5')
  assert.equal(secondary, '#d0d2d9')
  assert.equal(muted, '#b0b3bc')
  assert.equal(faint, '#858892')
  assert.equal(accent, '#60baff')
  assert.equal(good, '#3ad992')
  assert.equal(bad, '#ff7575')
  assert.equal(warn, '#fbc24e')

  assert.ok(luma(fg) < luma('#ffffff'))
  assert.ok(contrast(fg, '#000000') >= 18.0)
  assert.ok(contrast(secondary, '#000000') >= 12.0)
  assert.ok(contrast(muted, '#000000') >= 9.0)
  assert.ok(contrast(faint, '#000000') >= 5.0)
  assert.ok(contrast(accent, '#000000') >= 9.0)
  assert.ok(contrast(good, '#000000') >= 10.0)
  assert.ok(contrast(warn, '#000000') >= 11.5)
  assert.ok(contrast(bad, '#000000') >= 7.0)

  const borderAlphas = [
    '--exo-float-line',
    '--exo-hairline',
    '--exo-card-border',
    '--exo-control-border',
    '--exo-border-elevated',
    '--exo-border-strong',
  ].map((name) => {
    const raw = cssVar(voidBlock, name)
    const m = raw.match(/rgb\(255 255 255 \/ ([0-9.]+)\)/)
    assert.ok(m, `${name} must use white alpha architectural hairline: ${raw}`)
    return Number(m[1])
  })
  for (let i = 1; i < borderAlphas.length; i++) {
    assert.ok(borderAlphas[i - 1] < borderAlphas[i], `border ladder must be strictly monotonic: ${borderAlphas}`)
  }

  assert.doesNotMatch(glass, /:root\[data-exo-theme="dark"\]/, 'dark theme must inherit Obsidian Void #000000')
})

test('Zero legacy resting gray slabs, zero fake drop shadows, and zero cursor-shine', () => {
  const chromeCssFiles = [
    'src/ExoCinema/wwwroot/glass.css',
    'src/ExoCinema/wwwroot/app.css',
    'src/ExoCinema/wwwroot/player.css',
    'src/ExoCinema/wwwroot/boot.css',
    'setup/page/setup.css',
  ]
  const forbiddenGrays = /#(121212|272727|1e1e1e|1f1f1f|2a2a2a|2c2c2c|2e2e2e|1a1a1a|222222|3a3a3a)\b/i

  for (const file of chromeCssFiles) {
    const css = read(file)
    assert.doesNotMatch(css, forbiddenGrays, `${file} contains legacy resting gray color`)
    assert.doesNotMatch(css, /--glassy-shadow-raised/, `${file} must not define or use --glassy-shadow-raised`)
    assert.doesNotMatch(css, /--glass-x|--glass-y/, `${file} must not use cursor-shine coordinates`)
    for (const m of css.matchAll(/box-shadow:\s*([^;]+);/g)) {
      const value = m[1].trim()
      assert.match(
        value,
        /^(?:none|inset\s+0\s+0\s+0\s+(?:1px|var\(--exo-hair(?:,\s*1px)?\))\s+(?:var\(--[^)]+\)|rgb\([^)]+\)|[A-Za-z]+)|var\(--(?:exo-rim|exo-rim-pressed|exo-glass-rim|exo-field-rim|glassy-ring(?:-elevated|-media)?)\))$/,
        `${file} contains non-hairline box-shadow: ${value}`,
      )
    }
  }

  const iconsJs = read('src/ExoCinema/wwwroot/icons.js')
  assert.doesNotMatch(iconsJs, /--glass-x|--glass-y/, 'icons.js must not set cursor spotlight coordinates')

  const bootCss = read('src/ExoCinema/wwwroot/boot.css')
  assert.doesNotMatch(bootCss, /radial-gradient/, 'boot.css must not render a resting radial glow over black')

  const setupCss = read('setup/page/setup.css')
  assert.equal(cssVar(setupCss, '--exo-clear'), '#000000', 'Setup resting controls must sit on pure #000000')
})

test('Adaptive liquid glass auto-shuts off over black and activates only over media or art', () => {
  const glass = read('src/ExoCinema/wwwroot/glass.css')
  const baseGlass = glass.slice(glass.indexOf('\n.exo-glass {'), glass.indexOf('\n.exo-glass .is-primary'))
  assert.match(baseGlass, /backdrop-filter:\s*none;/, 'base .exo-glass must shut off backdrop blur over black')
  assert.match(baseGlass, /background-color:\s*var\(--exo-solid-fill\);/)

  const basePanel = glass.slice(glass.indexOf('\n.exo-glass.is-panel {'), glass.indexOf('\n.exo-glass:is('))
  assert.match(basePanel, /backdrop-filter:\s*none;/, 'base .exo-glass.is-panel must shut off backdrop blur over black')
  assert.match(basePanel, /background-color:\s*var\(--exo-solid-panel\);/)

  assert.match(
    glass,
    /\.exo-glass:is\(\.is-over-art,\s*\.is-over-media,\s*\[data-glass-backdrop="media"\]\)[\s\S]*?backdrop-filter:\s*var\(--exo-control-glass-media\);/,
  )
  assert.match(glass, /\.exo-glass\[data-glass-backdrop="black"\][\s\S]*?backdrop-filter:\s*none;/)
  assert.match(glass, /:root\[data-material="solid"\] \.exo-glass[\s\S]*?backdrop-filter:\s*none;/)

  const appJs = read('src/ExoCinema/wwwroot/app.js')
  const fnStart = appJs.indexOf('function glassBackdropForRect(')
  const fnEnd = appJs.indexOf('\n}\n', fnStart) + 3
  assert.ok(fnStart >= 0 && fnEnd > fnStart)
  const ctx = {}
  vm.runInNewContext(appJs.slice(fnStart, fnEnd), ctx, { filename: 'app.js' })

  const barRect = { left: 10, top: 8, right: 1270, bottom: 44, width: 1260, height: 36 }
  assert.equal(ctx.glassBackdropForRect(barRect, []), 'black')
  assert.equal(
    ctx.glassBackdropForRect(barRect, [{ left: 0, top: 72, right: 1280, bottom: 500, width: 1280, height: 428 }]),
    'black',
  )
  assert.equal(
    ctx.glassBackdropForRect(barRect, [{ left: 0, top: 0, right: 1280, bottom: 600, width: 1280, height: 600 }]),
    'media',
  )
  assert.equal(
    ctx.glassBackdropForRect(barRect, [{ left: 0, top: -620, right: 1280, bottom: -20, width: 1280, height: 600 }]),
    'black',
  )
})

test('Player glass and GLSL shader shut off over pure black and activate over live video', () => {
  const playerJs = read('src/ExoCinema/wwwroot/player.js')
  const start = playerJs.indexOf('function hasActiveVideo()')
  const end = playerJs.indexOf('function sendGlass()')
  assert.ok(start >= 0 && end > start)

  const runShapes = ({ inPlayerNow, material, loading, eof, width, duration }) => {
    const fakeEl = {
      hidden: false,
      classList: { contains: () => false },
      getBoundingClientRect: () => ({ left: 10, top: 8, width: 200, height: 36 }),
      parentElement: null,
    }
    const ctx = {
      inPlayer: () => inPlayerNow,
      state: { loading, duration, props: { 'eof-reached': eof, 'video-params/w': width } },
      stage: { dataset: {} },
      document: {
        body: {},
        documentElement: { dataset: { material } },
        querySelectorAll: () => [fakeEl],
      },
      getComputedStyle: () => ({ opacity: '1', borderTopLeftRadius: '18px' }),
      dpr: () => 1,
      half: (v) => v,
    }
    vm.runInNewContext(playerJs.slice(start, end), ctx, { filename: 'player.js' })
    ctx.syncVideoBackdrop()
    return { active: ctx.stage.dataset.videoActive, shapes: [...ctx.glassShapes()] }
  }

  assert.deepEqual(runShapes({ inPlayerNow: true, material: 'glass', loading: true, eof: false, width: 0, duration: 0 }), {
    active: 'false',
    shapes: [],
  })
  assert.deepEqual(runShapes({ inPlayerNow: true, material: 'solid', loading: false, eof: false, width: 1920, duration: 120 }), {
    active: 'true',
    shapes: [],
  })
  assert.deepEqual(runShapes({ inPlayerNow: false, material: 'glass', loading: false, eof: false, width: 1920, duration: 120 }), {
    active: 'false',
    shapes: [],
  })
  const live = runShapes({ inPlayerNow: true, material: 'glass', loading: false, eof: false, width: 1920, duration: 120 })
  assert.equal(live.active, 'true')
  assert.equal(live.shapes.length, 1)

  const glsl = read('src/ExoCinema/Shaders/exo-glass.glsl')
  assert.equal((glsl.match(/\/\/!WHEN exoN 0 >/g) ?? []).length, 2)
  assert.equal((glsl.match(/bool exoIsBlackSpan\(/g) ?? []).length, 2)
  assert.match(glsl, /if \(exoIsBlackSpan\(step, reach\)\) return vec4\(0\.0, 0\.0, 0\.0, 1\.0\);/)
  assert.match(glsl, /if \(max\(max\(c\.r, c\.g\), c\.b\) < 0\.002\) return vec3\(0\.0\);/)
})

test('Custom AMOLED scrollbar has transparent track, 4px rest / 6px hover hairline thumb, and Glacial Cobalt hover', () => {
  const glass = read('src/ExoCinema/wwwroot/glass.css')
  assert.doesNotMatch(glass, /^\*\s*\{\s*scrollbar-width:\s*none;/m, 'global scrollbar-width: none disables ::-webkit-scrollbar')
  assert.match(glass, /::-webkit-scrollbar\s*\{[\s\S]*?width:\s*8px;[\s\S]*?background:\s*transparent;/)
  assert.match(glass, /::-webkit-scrollbar-track[\s\S]*?background:\s*transparent;/)
  assert.match(glass, /::-webkit-scrollbar-button\s*\{[\s\S]*?display:\s*none;/)
  assert.match(
    glass,
    /::-webkit-scrollbar-thumb\s*\{[\s\S]*?min-height:\s*28px;[\s\S]*?border:\s*2px solid transparent;[\s\S]*?background-clip:\s*content-box;[\s\S]*?background-color:\s*var\(--exo-scrollbar-thumb\);/,
  )
  assert.equal(cssVar(glass, '--exo-scrollbar-thumb'), 'rgb(255 255 255 / 0.18)')
  assert.equal(cssVar(glass, '--exo-scrollbar-thumb-active'), 'rgb(255 255 255 / 0.40)')
  assert.equal(cssVar(glass, '--exo-scrollbar-thumb-hover'), 'rgb(96 186 255 / 0.85)')
  assert.match(glass, /::-webkit-scrollbar-thumb:hover\s*\{[\s\S]*?border-width:\s*1px;[\s\S]*?background-color:\s*var\(--exo-scrollbar-thumb-hover\);/)
})

test('Critically-damped motion, reduced-motion media queries, and bounded dialog no-scroll sizing', () => {
  const appCss = read('src/ExoCinema/wwwroot/app.css')
  const setupCss = read('setup/page/setup.css')
  const playerCss = read('src/ExoCinema/wwwroot/player.css')
  const bootCss = read('src/ExoCinema/wwwroot/boot.css')

  for (const css of [appCss, setupCss]) {
    assert.equal(cssVar(css, '--dur-press'), '75ms')
    assert.equal(cssVar(css, '--dur-quick'), '100ms')
    assert.equal(cssVar(css, '--dur-base'), '135ms')
    assert.equal(cssVar(css, '--dur-move'), '170ms')
    assert.equal(cssVar(css, '--dur-flight'), '230ms')
    assert.match(css, /--ease-spring:\s*linear\(/)
  }

  for (const css of [appCss, setupCss, playerCss, bootCss]) {
    assert.match(css, /@media \(prefers-reduced-motion: reduce\)/)
  }

  assert.match(appCss, /\.settings-sheet\s*\{[\s\S]*?height:\s*min\(calc\(820px \* var\(--exo-scale, 1\)\),\s*100%\);/)
  assert.match(appCss, /\.settings-scroll\s*\{[\s\S]*?gap:\s*16px;/)
  assert.match(appCss, /\.settings-sheet \.set-row\s*\{\s*min-height:\s*50px;/)
  assert.match(appCss, /\.signin-room\s*\{\s*min-height:\s*100dvh;/)
})

test('PRIVACY.md compliance: zero third-party font or icon CDN references in UI assets', () => {
  const scanDirs = ['src/ExoCinema/wwwroot', 'setup/page']
  const cdn = /https?:\/\/(?:fonts\.googleapis\.com|fonts\.gstatic\.com|cdn\.jsdelivr\.net|unpkg\.com|cdnjs\.cloudflare\.com|kit\.fontawesome\.com)/i
  for (const dir of scanDirs) {
    for (const file of readdirSync(new URL(dir, rootUrl))) {
      if (!/\.(html|css|js|svg|json)$/i.test(file)) continue
      const content = read(`${dir}/${file}`)
      assert.doesNotMatch(content, cdn, `${dir}/${file} must not reference external font/icon CDNs`)
    }
  }
})
