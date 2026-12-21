const assert = require('node:assert/strict')
const { spawnSync } = require('node:child_process')
const { gen, property } = require('@anomaly/tear/pbt')
const { propTest } = require('@anomaly/tear/pbt/node')

const runner = process.env.EXO_CINEMA_UI_TEST_BIN
assert.ok(runner, 'Set EXO_CINEMA_UI_TEST_BIN to the exo-cinema-ui cargo test executable')

propTest('Only the latest generation can replace saved and live library pages',
  { maxRuns: 64 },
  property(gen.int({ min: 1, max: 16 }), gen.int({ min: 1, max: 6 }), gen.bool(),
    (generation, replacements, lateFirst) => {
      const run = spawnSync(runner, ['--ignored', '--exact', 'shell::tests::snapshot_generation_trace', '--nocapture'], {
        encoding: 'utf8',
        timeout: 30_000,
        env: { ...process.env, EXO_SNAPSHOT_TRACE: JSON.stringify([generation, replacements, lateFirst]) },
      })
      assert.ifError(run.error)
      assert.equal(run.status, 0, run.stdout + run.stderr)
      const match = run.stdout.match(/snapshot trace: (.*)/)
      assert.ok(match, run.stdout + run.stderr)
      const trace = JSON.parse(match[1])
      assert.equal(trace.initial, 'Saved', 'paint the saved page during refresh')
      assert.equal(trace.stale, lateFirst ? 'Saved' : 'Fresh', 'ignore superseded refreshes')
      assert.equal(trace.fresh, 'Fresh', 'publish the current refresh')
      assert.equal(trace.newest, 'Newest', 'a previous page cannot replace a newer load')
    }))