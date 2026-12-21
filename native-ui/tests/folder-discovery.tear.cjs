const assert = require('node:assert/strict')
const { spawnSync } = require('node:child_process')
const { gen, property } = require('@anomaly/tear/pbt')
const { propTest } = require('@anomaly/tear/pbt/node')

const runner = process.env.EXO_CINEMA_HOST_TEST_BIN
assert.ok(runner, 'Set EXO_CINEMA_HOST_TEST_BIN to the ExoCinema.Tests executable')

propTest('Overlapping Home loads discover folders once per signed-in server',
  { maxRuns: 16 },
  property(gen.array(gen.int({ min: 0, max: 5 }), { minLength: 2, maxLength: 4 }), sessions => {
    const run = spawnSync(runner, ['-noColor', '-method', 'ExoCinema.Tests.JellyfinTests.Concurrent_folder_discovery_is_scoped_to_the_signed_in_server'], {
      encoding: 'utf8',
      timeout: 30_000,
      env: { ...process.env, EXO_CINEMA_FOLDER_SESSIONS: sessions.join(',') },
    })
    assert.ifError(run.error)
    assert.equal(run.status, 0, run.stdout + run.stderr)
    assert.match(run.stdout, /Total:\s+1\b/)
  }))
