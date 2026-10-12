const vm = require('vm');
const fs = require('fs');

const file = SUITE.slug + '.js';
const CASE_TIMEOUT_MS = 2000;
const MAX_VALUE = 160;
const MAX_LOGS = 20;

const logs = [];
const show = (v) => {
  const s = v === undefined ? 'undefined' : JSON.stringify(v);
  return s.length > MAX_VALUE ? s.slice(0, MAX_VALUE - 1) + '…' : s;
};
const ctx = vm.createContext({
  console: { log: (...a) => { if (logs.length < MAX_LOGS) logs.push(a.map((x) => typeof x === 'string' ? x : show(x)).join(' ')); } },
});

const report = (r) => process.stdout.write(JSON.stringify(r) + '\n');

const trace = (e) => {
  if (!e || typeof e.stack !== 'string') return String(e);
  const frames = e.stack.split('\n').filter((f) => f.trim().startsWith('at ') && f.includes(file));
  return [`${e.name}: ${e.message}`, ...frames].join('\n');
};

try {
  new vm.Script(fs.readFileSync(process.argv[2], 'utf8'), { filename: file }).runInContext(ctx, { timeout: CASE_TIMEOUT_MS });
} catch (e) {
  const where = typeof e.stack === 'string' && e.stack.startsWith(file) ? ` (${e.stack.split('\n')[0]})` : '';
  report({ status: 'load_error', message: `${e.name}: ${e.message}${where}` });
  process.exit(0);
}

if (vm.runInContext(`typeof ${SUITE.entry}`, ctx) !== 'function') {
  report({ status: 'load_error', message: `${SUITE.entry} is not defined. Keep the starter's function name.` });
  process.exit(0);
}

const canon = (v, unordered) => {
  if (unordered && Array.isArray(v)) return JSON.stringify(v.map((x) => JSON.stringify(x)).sort());
  return JSON.stringify(v);
};

let passed = 0;
for (let i = 0; i < SUITE.cases.length; i++) {
  const c = SUITE.cases[i];
  logs.length = 0;
  ctx.__args = JSON.parse(JSON.stringify(c.in));
  let got, error = null, timedOut = false;
  try {
    got = vm.runInContext(`${SUITE.entry}(...__args)`, ctx, { timeout: CASE_TIMEOUT_MS });
  } catch (e) {
    if (e && e.code === 'ERR_SCRIPT_EXECUTION_TIMEOUT') timedOut = true;
    else error = trace(e);
  }
  const unordered = SUITE.check === 'unordered';
  if (!timedOut && error === null && got !== undefined && canon(got, unordered) === canon(c.out, unordered)) {
    passed++;
    continue;
  }
  report({
    status: 'fail', passed, total: SUITE.cases.length,
    failure: {
      case: i + 1, example: !!c.example,
      input: SUITE.inputs.map((name, k) => [name, show(c.in[k])]),
      expected: show(c.out),
      got: timedOut || error !== null ? null : show(got),
      error, timedOut, logs: logs.slice(),
    },
  });
  process.exit(0);
}
report({ status: 'pass', total: SUITE.cases.length });
