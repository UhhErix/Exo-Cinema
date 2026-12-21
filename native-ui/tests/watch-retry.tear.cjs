const assert = require('node:assert/strict')
const { spawnSync } = require('node:child_process')
const { gen, property } = require('@anomaly/tear/pbt')
const { propTest } = require('@anomaly/tear/pbt/node')

const runner = process.env.EXO_CINEMA_UI_TEST_BIN
assert.ok(runner, 'Set EXO_CINEMA_UI_TEST_BIN to the exo-cinema-ui cargo test executable')

propTest('Late watch retries stop at completion, replacement or the three-read bound',
  { maxRuns: 64 },
  property(gen.int({ min: 1, max: 32 }), gen.int({ min: 1, max: 5 }), gen.int({ min: 1, max: 9 }),
    (generation, completeAt, replaceAt) => {
      const run = spawnSync(runner, ['--ignored', '--exact', 'shell::tests::watch_retry_trace', '--nocapture'], {
        encoding: 'utf8',
        timeout: 30_000,
        env: { ...process.env, EXO_WATCH_TRACE: JSON.stringify([generation, completeAt, replaceAt]) },
      })
      assert.ifError(run.error)
      assert.equal(run.status, 0, run.stdout + run.stderr)
      const match = run.stdout.match(/watch trace: (.*)/)
      assert.ok(match, run.stdout + run.stderr)
      const trace = JSON.parse(match[1])
      const reads = Math.min(3, completeAt, Math.floor(replaceAt / 2))
      const published = Math.min(3, completeAt, Math.floor((replaceAt - 1) / 2))
      assert.equal(trace.reads, reads, 'never read after a new load, a complete answer or the bound')
      assert.equal(trace.updates, published, 'ignore an answer superseded in flight')
      assert.equal(trace.last, published, 'retain the latest accepted watch data')
      assert.equal(trace.exhausted, completeAt > 3 && replaceAt > 6, 'only log exhaustion after three late replies')
      assert.deepEqual(trace.delays, [1500, 3000, 6000].slice(0, Math.min(completeAt, Math.ceil(replaceAt / 2))))
    }))
