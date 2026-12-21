const assert = require('node:assert/strict')
const { spawnSync } = require('node:child_process')
const { gen, property } = require('@anomaly/tear/pbt')
const { propTest } = require('@anomaly/tear/pbt/node')

const runner = process.env.EXO_CINEMA_UI_TEST_BIN
assert.ok(runner, 'Set EXO_CINEMA_UI_TEST_BIN to the exo-cinema-ui cargo test executable')
const name = 'cinema_proof::tests::offline_poll_leaves_host_replies_alone_and_times_answers_from_arrival'

propTest('Offline player timers and pending host replies survive a late first poll',
  { maxRuns: 24 },
  property(gen.int({ min: 1, max: 3600 }), start => {
    const run = spawnSync(runner, ['--ignored', '--exact', name], {
      encoding: 'utf8',
      timeout: 30_000,
      env: { ...process.env, EXO_IDLE_POLL_START: String(start) },
    })
    assert.ifError(run.error)
    assert.equal(run.status, 0, run.stdout + run.stderr)
    assert.match(run.stdout, /1 passed; 0 failed/)
  }))
