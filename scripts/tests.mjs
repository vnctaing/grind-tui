#!/usr/bin/env node

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const MIN_CASES = 10;
const MAX_CASES = 20;
const MAX_CASE_BYTES = 4096;
const WALL_CLOCK_MS = 10_000;

const argv = process.argv.slice(2);
const rootFlag = argv.indexOf('--root');
const ROOT = rootFlag >= 0
  ? path.resolve(argv.splice(rootFlag, 2)[1])
  : path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const [command, ...rest] = argv;

const paths = {
  catalog: path.join(ROOT, 'data/catalog.json'),
  tests: path.join(ROOT, 'data/tests'),
  refs: path.join(ROOT, 'scripts/refs'),
  harness: path.join(ROOT, 'src/runner/harness.js'),
};

const catalog = JSON.parse(fs.readFileSync(paths.catalog, 'utf8'));
const problems = new Map(catalog.problems.map((p) => [p.slug, p]));

const OUTPUT_RE = /^\s*(?:\*\*)?Output:?(?:\*\*)?:?[ \t]*(.*)$/;
const INPUT_RE = /^\s*(?:\*\*)?Input:?(?:\*\*)?:?[ \t]*(.+)$/gm;

function shapeOf(starter) {
  if (/\.prototype\.|^class /m.test(starter)) return 'design';
  if (/isBadVersion/.test(starter)) return 'interactive';
  if (/var serialize\b/.test(starter)) return 'codec';
  return 'function';
}

function parsesAsJson(text) {
  try {
    JSON.parse(text);
    return true;
  } catch {
    return false;
  }
}

function exampleOutputs(desc) {
  const lines = desc.split('\n');
  const outputs = [];
  lines.forEach((line, i) => {
    const m = line.match(OUTPUT_RE);
    if (!m) return;
    if (m[1].trim()) return outputs.push(m[1].trim());
    const rest = lines.slice(i + 1).map((l) => l.trim());
    let j = rest.findIndex(Boolean);
    if (j < 0) return;
    let text = rest[j];
    while (!parsesAsJson(text) && rest[++j]) text += rest[j];
    outputs.push(text);
  });
  return outputs;
}

function parseExamples(problem) {
  const outputs = exampleOutputs(problem.body.description);
  const lines = problem.examples.split('\n').filter((l) => l.trim() !== '');
  if (outputs.length === 0 || lines.length % outputs.length !== 0) {
    throw new Error(`cannot split ${lines.length} example input lines across ${outputs.length} outputs`);
  }
  const per = lines.length / outputs.length;
  return outputs.map((out, i) => ({
    in: lines.slice(i * per, (i + 1) * per).map((l) => JSON.parse(l)),
    out: JSON.parse(out),
  }));
}

function declares(starter, name) {
  return new RegExp(`(?:var|let|const|function|class)\\s+${name}\\b`).test(starter);
}

function jsdocParams(starter) {
  const block = starter.slice(0, starter.search(/^(?:var|let|const|function|class)\s/m));
  const lastDoc = block.slice(block.lastIndexOf('/**'));
  return {
    params: [...lastDoc.matchAll(/@param\s*\{([^}]*)\}\s*(\w+)/g)].map((m) => ({ type: m[1].trim(), name: m[2] })),
    ret: (lastDoc.match(/@return\s*\{([^}]*)\}/) || [, ''])[1].trim(),
  };
}

function inputNames(problem, count, fallback) {
  const first = [...problem.body.description.matchAll(INPUT_RE)][0];
  const names = first ? [...first[1].matchAll(/(?:^|,\s*)([A-Za-z_]\w*)\s*=\s*/g)].map((m) => m[1]) : [];
  if (names.length === count) return names;
  return Array.from({ length: count }, (_, i) => fallback[i] || `input${i + 1}`);
}

function scaffoldSuite(slug) {
  const problem = problems.get(slug);
  if (!problem) throw new Error('not in the catalog');
  const starter = problem.body.starter;
  const kind = shapeOf(starter);
  const examples = parseExamples(problem).map((e) => ({ ...e, example: true }));
  const check = /any order/i.test(problem.body.description) ? 'unordered' : 'exact';

  if (kind === 'design') {
    const entry = starter.match(/^(?:var|class)\s+(\w+)/m)[1];
    return { slug, kind, entry, check, cases: examples };
  }
  if (kind === 'interactive') {
    const inputs = inputNames(problem, examples[0].in.length, ['n']);
    return { slug, kind, entry: 'solution', mock: 'isBadVersion', inputs, maxCalls: 64, check, cases: examples };
  }
  if (kind === 'codec') {
    return { slug, kind, entry: ['serialize', 'deserialize'], inputs: ['root'], cases: examples.map(({ in: input }) => ({ in: input, example: true })) };
  }

  const entry = starter.match(/^(?:var|let|const|function)\s+(\w+)/m)[1];
  const { params: doc, ret } = jsdocParams(starter);
  const inputs = inputNames(problem, examples[0].in.length, doc.map((p) => p.name));
  const hidden = inputs.length > doc.length;
  const firstIn = examples[0].in;
  const params = [];
  doc.forEach((p, i) => {
    if (p.type === 'ListNode[]') params.push({ lists: i });
    else if (p.type === 'ListNode' && hidden && i === doc.length - 1) params.push({ listCycle: [i, i + 1] });
    else if (p.type === 'ListNode') params.push({ list: i });
    else if (p.type === 'TreeNode' && i > 0 && !Array.isArray(firstIn[i]) && doc[0].type === 'TreeNode') params.push({ treeNode: [0, i] });
    else if (p.type === 'TreeNode') params.push({ tree: i });
    else if (p.type === '_Node') params.push({ graph: i });
    else params.push('json');
  });
  const usesTreeNode = params.some((p) => typeof p === 'object' && 'treeNode' in p);
  const output = ret === 'ListNode' ? 'list'
    : ret === 'TreeNode' ? (usesTreeNode ? 'treeVal' : 'tree')
    : ret === '_Node' ? 'graph'
    : ret === 'void' ? { arg: 0 }
    : 'json';
  const plainParams = params.every((p) => p === 'json') && !hidden;
  return { slug, kind, entry, inputs, params: plainParams ? null : params, output, check, cases: examples };
}

function scaffold(slugs) {
  fs.mkdirSync(paths.tests, { recursive: true });
  let failed = 0;
  for (const slug of slugs) {
    const file = path.join(paths.tests, `${slug}.json`);
    if (fs.existsSync(file)) {
      console.log(`SKIP ${slug}: ${path.relative(ROOT, file)} exists`);
      continue;
    }
    try {
      fs.writeFileSync(file, formatSuite(scaffoldSuite(slug)));
      console.log(`WROTE ${path.relative(ROOT, file)}`);
    } catch (e) {
      failed++;
      console.log(`FAIL ${slug}: ${e.message}`);
    }
  }
  return failed === 0;
}

function formatSuite(suite) {
  const head = Object.entries(suite)
    .filter(([k]) => k !== 'cases')
    .map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)}`);
  const cases = suite.cases.map((c) => '    ' + JSON.stringify(c));
  return `{\n${head.join(',\n')},\n  "cases": [\n${cases.join(',\n')}\n  ]\n}\n`;
}

let permissionFlag;
function nodePermissionFlag() {
  if (permissionFlag) return permissionFlag;
  const [major, minor] = process.versions.node.split('.').map(Number);
  if (major < 20) throw new Error(`node ${process.versions.node} has no permission model; need 20+`);
  permissionFlag = major > 22 || (major === 22 && minor >= 13) ? '--permission' : '--experimental-permission';
  return permissionFlag;
}

function runHarness(suite, file) {
  const real = fs.realpathSync(file);
  const harness = fs.readFileSync(paths.harness, 'utf8');
  const res = spawnSync(
    process.execPath,
    [nodePermissionFlag(), `--allow-fs-read=${real}`, '--max-old-space-size=256', '-', real],
    { input: `const SUITE = ${JSON.stringify(suite)};\n${harness}`, encoding: 'utf8', timeout: WALL_CLOCK_MS },
  );
  const lines = (res.stdout || '').split('\n').filter(Boolean);
  if (res.error || res.status !== 0 || lines.length !== 1) {
    return { raw: res.stdout, report: { status: 'crashed', detail: (res.error && res.error.message) || res.stderr.trim().split('\n').slice(-3).join(' | ') } };
  }
  return { raw: lines[0], report: JSON.parse(lines[0]) };
}

const describe = (report) => {
  if (report.status === 'pass') return `pass ${report.total}/${report.total}`;
  if (report.status === 'fail') {
    const f = report.failure;
    const why = f.timedOut ? 'timed out' : f.error ? `threw ${f.error.split('\n')[0]}` : `expected ${f.expected} got ${f.got}`;
    return `${report.passed}/${report.total}, case ${f.case}: ${why}`;
  }
  return `${report.status}: ${report.message || report.detail}`;
};

function nesting(v) {
  return Array.isArray(v) ? 1 + Math.max(0, ...v.map(nesting)) : 0;
}

function unreachedTreeValues(levelOrder) {
  if (!Array.isArray(levelOrder) || levelOrder.length === 0) return null;
  let parents = levelOrder[0] === null ? 0 : 1;
  let next = 1;
  while (parents > 0 && next < levelOrder.length) {
    parents--;
    for (const v of levelOrder.slice(next, next + 2)) if (v !== null) parents++;
    next += 2;
  }
  const lost = levelOrder.slice(next).filter((v) => v !== null);
  return lost.length ? lost : null;
}

function referenceOutput(slug, entry, args) {
  const ctx = vm.createContext({ args });
  vm.runInContext(fs.readFileSync(path.join(paths.refs, `${slug}.js`), 'utf8'), ctx, { timeout: WALL_CLOCK_MS });
  return vm.runInContext(`${entry}(...args)`, ctx, { timeout: WALL_CLOCK_MS });
}

function exhaustiveProblem(suite, cases) {
  if (!fs.existsSync(path.join(paths.refs, `${suite.slug}.js`))) return 'needs the reference to show the next input does not fit';
  const ns = cases.map((c) => c.in);
  if (suite.kind !== 'function' || !ns.every((args) => args.length === 1 && Number.isInteger(args[0]))) {
    return 'only a function suite whose one input is an integer can be exhaustive';
  }
  const sorted = ns.map(([n]) => n).sort((a, b) => a - b);
  if (sorted.some((n, i) => i > 0 && n !== sorted[i - 1] + 1)) return `inputs ${JSON.stringify(sorted)} leave gaps`;
  const next = sorted[sorted.length - 1] + 1;
  const bytes = Buffer.byteLength(JSON.stringify({ in: [next], out: referenceOutput(suite.slug, suite.entry, [next]) }));
  if (bytes <= MAX_CASE_BYTES) return `n=${next} still fits (${bytes} bytes), so the cases do not cover every input that fits`;
  return null;
}

function checkSlug(slug, tmp) {
  const errors = [];
  const fail = (gate, msg) => errors.push(`gate ${gate} ${msg}`);
  const file = path.join(paths.tests, `${slug}.json`);
  let suite;
  try {
    suite = JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch (e) {
    return [`gate 1 cannot read ${path.relative(ROOT, file)}: ${e.message}`];
  }
  const problem = problems.get(slug);
  if (!problem) return ['gate 1 slug is not in the catalog'];
  const starter = problem.body.starter;

  if (suite.slug !== slug) fail(1, `slug field ${JSON.stringify(suite.slug)} does not match the file name`);
  const entries = Array.isArray(suite.entry) ? suite.entry : [suite.entry];
  for (const e of entries) if (typeof e !== 'string' || !declares(starter, e)) fail(1, `entry ${JSON.stringify(e)} is not declared by the starter`);
  const cases = Array.isArray(suite.cases) ? suite.cases : [];

  let examples;
  try {
    examples = parseExamples(problem);
  } catch (e) {
    fail(2, `cannot parse the LeetCode examples: ${e.message}`);
  }
  if (examples) {
    const marked = cases.filter((c) => c.example === true);
    const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
    if (marked.length !== examples.length) fail(2, `${examples.length} LeetCode examples but ${marked.length} cases marked "example": true`);
    examples.forEach((ex, i) => {
      const c = marked[i];
      if (!c) return;
      if (!same(c.in, ex.in)) fail(2, `example ${i + 1} input changed: ${JSON.stringify(c.in)} vs catalog ${JSON.stringify(ex.in)}`);
      if (suite.kind !== 'codec' && !same(c.out, ex.out)) fail(2, `example ${i + 1} output changed: ${JSON.stringify(c.out)} vs statement ${JSON.stringify(ex.out)}`);
    });
  }

  const treeArgs = suite.kind === 'codec' ? [0]
    : (suite.params || []).flatMap((p) => (p && typeof p === 'object' && 'tree' in p ? [p.tree] : []));
  cases.forEach((c, i) => {
    const trees = treeArgs.map((a) => c.in[a]);
    if (suite.output === 'tree' && c.out !== undefined) trees.push(c.out);
    for (const t of trees) {
      const lost = unreachedTreeValues(t);
      if (lost) fail(3, `case ${i + 1} tree ${JSON.stringify(t).slice(0, 60)} has values no parent reaches: ${JSON.stringify(lost)}`);
    }
  });

  const exampleCases = cases.filter((c) => c.example === true);
  const maxDepth = (i) => Math.max(...exampleCases.map((c) => nesting(c.in[i])));
  cases.forEach((c, i) => {
    if (c.example || !Array.isArray(c.in)) return;
    c.in.forEach((arg, a) => {
      if (exampleCases.length && nesting(arg) > maxDepth(a)) fail(3, `case ${i + 1} argument ${a + 1} is nested ${nesting(arg)} deep, the examples at most ${maxDepth(a)}`);
    });
  });

  if (suite.exhaustive !== undefined) {
    const why = suite.exhaustive === true ? exhaustiveProblem(suite, cases) : 'must be true when present';
    if (why) fail(3, `"exhaustive": ${why}`);
  }
  const minCases = suite.exhaustive === true ? 1 : MIN_CASES;
  if (cases.length < minCases || cases.length > MAX_CASES) fail(3, `${cases.length} cases, need ${minCases} to ${MAX_CASES}`);
  const seen = new Map();
  cases.forEach((c, i) => {
    const bytes = Buffer.byteLength(JSON.stringify(c));
    if (bytes > MAX_CASE_BYTES) fail(3, `case ${i + 1} is ${bytes} bytes, limit ${MAX_CASE_BYTES}`);
    const key = JSON.stringify(c.in);
    if (seen.has(key)) fail(3, `case ${i + 1} repeats the input of case ${seen.get(key)}`);
    else seen.set(key, i + 1);
  });

  const starterFile = path.join(tmp, `${slug}.js`);
  fs.writeFileSync(starterFile, starter);
  const starterRun = runHarness(suite, starterFile);
  if (starterRun.report.status === 'load_error' && starterRun.report.message.startsWith('Invalid test suite')) {
    fail(1, starterRun.report.message);
    return errors;
  }

  const ref = path.join(paths.refs, `${slug}.js`);
  if (!fs.existsSync(ref)) {
    fail(4, `missing ${path.relative(ROOT, ref)}`);
  } else {
    const first = runHarness(suite, ref);
    if (first.report.status !== 'pass') fail(4, `reference: ${describe(first.report)}`);
    else if (first.report.total !== cases.length) fail(4, `reference ran ${first.report.total} of ${cases.length} cases`);
    const second = runHarness(suite, ref);
    if (second.raw !== first.raw) fail(6, `reference reports differ between two runs: ${describe(first.report)} / ${describe(second.report)}`);
  }

  if (starterRun.report.status !== 'fail') fail(5, `starter must fail at least one case, got ${describe(starterRun.report)}`);
  return errors;
}

function check(slugs) {
  if (slugs.length === 0) {
    slugs = fs.existsSync(paths.tests)
      ? fs.readdirSync(paths.tests).filter((f) => f.endsWith('.json')).map((f) => f.slice(0, -5)).sort()
      : [];
  }
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'grind-check-'));
  let failed = 0;
  try {
    for (const slug of slugs) {
      const errors = checkSlug(slug, tmp);
      if (errors.length) failed++;
      console.log(errors.length ? `FAIL ${slug}: ${errors.join('; ')}` : `PASS ${slug}`);
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  console.log(`${slugs.length - failed}/${slugs.length} suites pass; bundle ${bundleBytes()} bytes`);
  return failed === 0;
}

function bundleBytes() {
  if (!fs.existsSync(paths.tests)) return 0;
  const files = fs.readdirSync(paths.tests).filter((f) => f.endsWith('.json'));
  const entryOverhead = (f) => Buffer.byteLength(JSON.stringify(f.slice(0, -5))) + 2;
  return files.reduce((sum, f) => sum + fs.statSync(path.join(paths.tests, f)).size + entryOverhead(f), 2);
}

function run([slug, file]) {
  if (!slug || !file) throw new Error('usage: tests.mjs run <slug> <file.js>');
  const suite = JSON.parse(fs.readFileSync(path.join(paths.tests, `${slug}.json`), 'utf8'));
  const { raw, report } = runHarness(suite, file);
  console.log(report.status === 'crashed' ? JSON.stringify(report) : raw);
  return report.status === 'pass';
}

const commands = { scaffold, check, run };
if (!commands[command]) {
  console.error('usage: tests.mjs [--root <dir>] scaffold <slug...> | check [slug...] | run <slug> <file.js>');
  process.exit(2);
}
process.exit(commands[command](rest) ? 0 : 1);
