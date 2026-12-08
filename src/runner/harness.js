const vm = require('vm');
const fs = require('fs');
const util = require('util');

const CASE_TIMEOUT_MS = 2000;
const LOG_LINES = 20;
const LOG_LINE_CHARS = 500;
const VALUE_CHARS = 160;
const STACK_FRAMES = 5;

function inContextLib(suiteJson, hostLog, userFile, valueChars, stackFrames) {
  'use strict';
  const suite = JSON.parse(suiteJson);
  const g = globalThis;

  function ListNode(val, next) {
    this.val = val === undefined ? 0 : val;
    this.next = next === undefined ? null : next;
  }
  function TreeNode(val, left, right) {
    this.val = val === undefined ? 0 : val;
    this.left = left === undefined ? null : left;
    this.right = right === undefined ? null : right;
  }
  const usesRandomList = (suite.params || []).some((p) => p !== null && typeof p === 'object' && 'randomList' in p);
  const _Node = usesRandomList
    ? function _Node(val, next, random) {
      this.val = val === undefined ? 0 : val;
      this.next = next === undefined ? null : next;
      this.random = random === undefined ? null : random;
    }
    : function _Node(val, neighbors) {
      this.val = val === undefined ? 0 : val;
      this.neighbors = neighbors === undefined ? [] : neighbors;
    };
  g.ListNode = ListNode;
  g.TreeNode = TreeNode;
  g._Node = _Node;

  const log = (...args) => hostLog(args);
  g.console = { log, info: log, warn: log, error: log, debug: log };

  class Rejection extends Error {}
  const reject = (message) => { throw new Rejection(message); };

  const render = (v) => {
    if (v === undefined) return 'undefined';
    if (typeof v === 'number' && !Number.isFinite(v)) return String(v);
    if (Array.isArray(v)) return '[' + v.map(render).join(',') + ']';
    if (v !== null && typeof v === 'object') {
      return '{' + Object.keys(v).map((k) => JSON.stringify(k) + ':' + render(v[k])).join(',') + '}';
    }
    return JSON.stringify(v);
  };
  const clip = (s, max = valueChars) => (s.length > max ? s.slice(0, max - 1) + '…' : s);
  const LEAD = 40;
  const clipAround = (s, at) => {
    if (s.length <= valueChars || at === null || at < valueChars - LEAD) return clip(s);
    const start = Math.min(at - LEAD, s.length - (valueChars - 1));
    const end = start + valueChars - 2;
    return '…' + s.slice(start, end) + (end < s.length ? '…' : '');
  };

  const plain = (v, depth = 0) => {
    if (depth > 1000) reject('Return value is nested too deeply (is it cyclic?)');
    if (v === null || typeof v !== 'object') {
      if (typeof v === 'function' || typeof v === 'symbol' || typeof v === 'bigint') {
        reject('Unsupported return value of type ' + typeof v);
      }
      return v;
    }
    if (Array.isArray(v) || ArrayBuffer.isView(v)) return Array.from(v, (x) => plain(x, depth + 1));
    const proto = Object.getPrototypeOf(v);
    if (proto !== Object.prototype && proto !== null) {
      reject('Unsupported return value: ' + ((v.constructor && v.constructor.name) || 'object') + '; return arrays and plain values');
    }
    const out = {};
    for (const k of Object.keys(v)) out[k] = plain(v[k], depth + 1);
    return out;
  };

  const equal = (a, b) => {
    if (a === b) return true;
    if (Array.isArray(a) && Array.isArray(b)) {
      return a.length === b.length && a.every((x, i) => equal(x, b[i]));
    }
    if (a && b && typeof a === 'object' && typeof b === 'object' && !Array.isArray(a) && !Array.isArray(b)) {
      const ka = Object.keys(a);
      return ka.length === Object.keys(b).length && ka.every((k) => Object.prototype.hasOwnProperty.call(b, k) && equal(a[k], b[k]));
    }
    return false;
  };

  const byRender = (a, b) => {
    const ra = render(a), rb = render(b);
    return ra < rb ? -1 : ra > rb ? 1 : 0;
  };
  const sortDeep = (v) => (Array.isArray(v) ? v.map(sortDeep).sort(byRender) : v);
  const close = (a, b) => {
    if (typeof a === 'number' && typeof b === 'number') {
      const d = Math.abs(a - b);
      return d <= 1e-5 || d <= 1e-5 * Math.abs(b);
    }
    if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((x, i) => close(x, b[i]));
    return equal(a, b);
  };
  const isPalindrome = (s) => s === s.split('').reverse().join('');
  const topologicalOrderProblem = (got, exp, [n, prerequisites]) => {
    if (exp.length === 0) return equal(got, []) ? null : 'expected [] because the prerequisites have a cycle';
    const at = new Map();
    if (Array.isArray(got)) got.forEach((c, i) => at.set(c, i));
    const isPermutation = Array.isArray(got) && got.length === n && at.size === n && got.every((c) => Number.isInteger(c) && c >= 0 && c < n);
    if (!isPermutation) return 'expected each of the ' + n + ' courses exactly once';
    const broken = prerequisites.find(([course, before]) => at.get(before) > at.get(course));
    return broken ? 'course ' + broken[0] + ' comes before its prerequisite ' + broken[1] : null;
  };

  const offsets = (arr) => {
    let at = 1;
    return arr.map((x) => { const o = at; at += render(x).length + 1; return o; });
  };
  const shown = (v) => clip(render(v), 40);
  const NOTHING = 'nothing';

  const firstDifference = (exp, got, same) => {
    if (Array.isArray(exp) && Array.isArray(got)) {
      const eo = offsets(exp), go = offsets(got);
      for (let i = 0; i < Math.max(exp.length, got.length); i++) {
        const here = { path: '[' + i + ']', expAt: i < exp.length ? eo[i] : null, gotAt: i < got.length ? go[i] : null };
        if (i >= exp.length || i >= got.length) {
          return { ...here, expected: i < exp.length ? shown(exp[i]) : NOTHING, got: i < got.length ? shown(got[i]) : NOTHING };
        }
        if (same(exp[i], got[i])) continue;
        const inner = firstDifference(exp[i], got[i], same);
        if (!inner) return { ...here, expected: shown(exp[i]), got: shown(got[i]) };
        const shift = (base, at) => (at === null ? base : base + at);
        return { ...inner, path: here.path + inner.path, expAt: shift(eo[i], inner.expAt), gotAt: shift(go[i], inner.gotAt) };
      }
      return null;
    }
    if (typeof exp === 'string' && typeof got === 'string') {
      let i = 0;
      while (i < exp.length && i < got.length && exp[i] === got[i]) i++;
      if (i === exp.length && i === got.length) return null;
      const at = (s) => (i < s.length ? JSON.stringify(s.slice(0, i)).length - 1 : null);
      const ch = (s) => (i < s.length ? JSON.stringify(s[i]) : NOTHING);
      return { path: '[' + i + ']', expected: ch(exp), got: ch(got), expAt: at(exp), gotAt: at(got) };
    }
    return null;
  };

  const charDifference = (exp, got) => {
    const re = render(exp), rg = render(got);
    let i = 0;
    while (i < re.length && i < rg.length && re[i] === rg[i]) i++;
    return { text: 'first difference at character ' + i + ' of the JSON', expAt: i, gotAt: i };
  };

  const unorderedDifference = (exp, got, key) => {
    if (!Array.isArray(exp) || !Array.isArray(got)) return null;
    const leftover = (from, against) => {
      const counts = new Map();
      for (const x of against) counts.set(key(x), (counts.get(key(x)) || 0) + 1);
      return from.findIndex((x) => {
        const n = counts.get(key(x)) || 0;
        if (n === 0) return true;
        counts.set(key(x), n - 1);
        return false;
      });
    };
    const missing = leftover(exp, got), extra = leftover(got, exp);
    const parts = [];
    if (missing >= 0) parts.push('missing ' + shown(exp[missing]));
    if (extra >= 0) parts.push('unexpected ' + shown(got[extra]));
    return {
      text: parts.join(' · ') + ' (order ignored)',
      expAt: missing >= 0 ? offsets(exp)[missing] : null,
      gotAt: extra >= 0 ? offsets(got)[extra] : null,
    };
  };

  const sentence = (d, label) =>
    d && { text: 'first difference at ' + label(d.path) + ': expected ' + d.expected + ', got ' + d.got, expAt: d.expAt, gotAt: d.gotAt };

  const describeDifference = (check, exp, got, raw, ops) => {
    const label = ops ? (path) => path.replace(/^\[(\d+)\]/, (m, k) => m + ' (' + ops[k] + ')') : (path) => path;
    if (check === 'unordered') return unorderedDifference(exp, got, render);
    if (check === 'unordered-deep') return unorderedDifference(exp, got, (x) => render(sortDeep(x)));
    if (check === 'palindrome-substring') return null;
    if (check === 'topological-order') return { text: topologicalOrderProblem(got, exp, raw), expAt: null, gotAt: null };
    const same = ops ? (a, b) => CHECKS[check](a, b, raw) : check === 'float' ? close : equal;
    const found = sentence(firstDifference(exp, got, same), label);
    if (found && check === 'float') found.text += ' (beyond 1e-5)';
    if (found) return found;
    const nested = (v) => v !== null && typeof v === 'object';
    return nested(exp) || nested(got) ? charDifference(exp, got) : null;
  };

  const CHECKS = {
    exact: (got, exp) => equal(got, exp),
    unordered: (got, exp) =>
      Array.isArray(got) && Array.isArray(exp) && equal(got.slice().sort(byRender), exp.slice().sort(byRender)),
    'unordered-deep': (got, exp) => equal(sortDeep(got), sortDeep(exp)),
    float: close,
    'palindrome-substring': (got, exp, raw) =>
      typeof got === 'string' && typeof exp === 'string' && got.length === exp.length &&
      raw[0].includes(got) && isPalindrome(got),
    'topological-order': (got, exp, raw) => topologicalOrderProblem(got, exp, raw) === null,
  };

  let inputNodes = new Set();
  const track = (node) => { inputNodes.add(node); return node; };

  const buildList = (vals) => {
    let head = null;
    for (let i = vals.length - 1; i >= 0; i--) head = track(new ListNode(vals[i], head));
    return head;
  };
  const buildTree = (vals) => {
    if (vals.length === 0 || vals[0] === null) return null;
    const root = track(new TreeNode(vals[0]));
    const queue = [root];
    let i = 1;
    for (let q = 0; q < queue.length && i < vals.length; q++) {
      const node = queue[q];
      for (const side of ['left', 'right']) {
        if (i < vals.length && vals[i] !== null) {
          node[side] = track(new TreeNode(vals[i]));
          queue.push(node[side]);
        }
        i++;
      }
    }
    return root;
  };
  const buildRandomList = (pairs) => {
    const nodes = pairs.map(([val]) => track(new _Node(val, null, null)));
    nodes.forEach((node, i) => {
      node.next = nodes[i + 1] || null;
      node.random = pairs[i][1] === null ? null : nodes[pairs[i][1]];
    });
    return nodes[0] || null;
  };
  const buildGraph = (adj) => {
    if (adj.length === 0) return null;
    const nodes = adj.map((_, i) => track(new _Node(i + 1)));
    adj.forEach((ns, i) => { nodes[i].neighbors = ns.map((v) => nodes[v - 1]); });
    return nodes[0];
  };
  const findInTree = (root, val) => {
    const stack = root ? [root] : [];
    while (stack.length) {
      const n = stack.pop();
      if (n.val === val) return n;
      if (n.right) stack.push(n.right);
      if (n.left) stack.push(n.left);
    }
    throw new Error('test suite error: no tree node with value ' + val);
  };

  const PARAMS = {
    json: (raw, i) => raw[i],
    list: (raw, i) => buildList(raw[i]),
    lists: (raw, i) => raw[i].map(buildList),
    listCycle: (raw, [i, pos]) => {
      const head = buildList(raw[i]);
      if (raw[pos] >= 0) {
        let tail = head, target = null;
        for (let k = 0; tail; k++) {
          if (k === raw[pos]) target = tail;
          if (!tail.next) break;
          tail = tail.next;
        }
        tail.next = target;
      }
      return head;
    },
    tree: (raw, i, treesByInput) => {
      if (!treesByInput.has(i)) treesByInput.set(i, buildTree(raw[i]));
      return treesByInput.get(i);
    },
    treeNode: (raw, [t, v], treesByInput) => findInTree(PARAMS.tree(raw, t, treesByInput), raw[v]),
    graph: (raw, i) => buildGraph(raw[i]),
    randomList: (raw, i) => buildRandomList(raw[i]),
  };
  const specName = (spec) => (spec === null ? 'json' : typeof spec === 'string' ? spec : Object.keys(spec)[0]);
  const specArg = (spec, i) => (spec === null || typeof spec === 'string' ? i : spec[specName(spec)]);
  const buildArgs = (params, raw) => {
    const treesByInput = new Map();
    const specs = params === null || params === undefined ? raw.map(() => 'json') : params;
    return specs.map((spec, i) => PARAMS[specName(spec)](raw, specArg(spec, i), treesByInput));
  };

  const notShared = (node, what) => {
    if (inputNodes.has(node)) reject('Returned ' + what + ' reuses a node from the input; build new nodes');
  };
  const walkList = (head) => {
    const out = [], seen = new Set();
    for (let n = head; n; n = n.next) {
      if (seen.has(n)) reject('Returned list has a cycle');
      seen.add(n);
      out.push(n.val);
    }
    return out;
  };
  const walkTree = (root, shared) => {
    const out = [], queue = [root], seen = new Set();
    for (let q = 0; q < queue.length; q++) {
      const n = queue[q];
      if (n === null || n === undefined) { out.push(null); continue; }
      if (seen.has(n)) reject('Returned tree has a cycle or a node reached twice');
      if (shared) notShared(n, 'tree');
      seen.add(n);
      out.push(n.val);
      queue.push(n.left === undefined ? null : n.left, n.right === undefined ? null : n.right);
    }
    while (out.length && out[out.length - 1] === null) out.pop();
    return out;
  };
  const walkRandomList = (head) => {
    const nodes = [], index = new Map();
    for (let n = head; n; n = n.next) {
      if (index.has(n)) reject('Returned list has a cycle');
      notShared(n, 'list');
      index.set(n, nodes.length);
      nodes.push(n);
    }
    return nodes.map((n) => {
      if (n.random === null || n.random === undefined) return [n.val, null];
      notShared(n.random, 'list');
      if (!index.has(n.random)) reject('A random pointer points outside the returned list');
      return [n.val, index.get(n.random)];
    });
  };
  const walkGraph = (start) => {
    if (start === null || start === undefined) return [];
    const byVal = new Map(), queue = [start];
    while (queue.length) {
      const n = queue.shift();
      if (byVal.get(n.val) === n) continue;
      if (byVal.has(n.val)) reject('Returned graph has two nodes with value ' + n.val);
      notShared(n, 'graph');
      byVal.set(n.val, n);
      for (const m of n.neighbors) queue.push(m);
    }
    const out = [];
    for (let v = 1; v <= byVal.size; v++) {
      if (!byVal.has(v)) reject('Returned graph is missing the node with value ' + v);
      out.push(byVal.get(v).neighbors.map((m) => m.val));
    }
    return out;
  };

  const OUTPUTS = {
    json: (got) => plain(got),
    list: (got) => walkList(got),
    tree: (got) => walkTree(got, false),
    treeVal: (got) => (got === null || got === undefined ? plain(got) : plain(got.val)),
    graph: (got) => walkGraph(got),
    randomList: (got) => walkRandomList(got),
    arg: (got, i, args) => {
      const param = (suite.params || [])[i];
      return specName(param === undefined ? null : param) === 'list' ? walkList(args[i]) : plain(args[i]);
    },
  };
  const readOutput = (spec, got, args) => OUTPUTS[specName(spec)](got, specArg(spec, 0), args);

  const MOCKS = {
    isBadVersion: {
      build: ([, bad]) => (version) => version >= bad,
      args: ([n]) => [n],
    },
  };

  const DESIGN_LABELS = ['operations', 'arguments'];

  const KINDS = {
    function(c, [fn]) {
      const args = buildArgs(suite.params, c.in);
      const result = fn(...args);
      return { got: readOutput(suite.output || 'json', result, args), expected: c.out };
    },
    design(c, [Cls]) {
      const [ops, argLists] = c.in;
      const instance = new Cls(...argLists[0]);
      const got = [null];
      for (let k = 1; k < ops.length; k++) {
        if (typeof instance[ops[k]] !== 'function') throw new TypeError(suite.entry + '.' + ops[k] + ' is not a function');
        got.push(instance[ops[k]](...argLists[k]));
      }
      const plainGot = got.map((v, k) => (v === undefined && c.out[k] === null ? null : plain(v)));
      return { got: plainGot, expected: c.out, perOp: true };
    },
    interactive(c, [factory]) {
      const mock = MOCKS[suite.mock];
      const answer = mock.build(c.in);
      let calls = 0;
      const api = (...a) => { calls++; return answer(...a); };
      const result = factory(api)(...mock.args(c.in));
      if (calls > suite.maxCalls) reject('Called ' + suite.mock + ' ' + calls + ' times; the limit is ' + suite.maxCalls);
      return { got: plain(result), expected: c.out };
    },
    codec(c, [serialize, deserialize]) {
      const data = serialize(buildTree(c.in[0]));
      if (typeof data !== 'string') reject('serialize must return a string, got ' + render(plain(data)));
      const expected = walkTree(buildTree(c.in[0]), false);
      return { got: walkTree(deserialize(data), true), expected };
    },
  };

  const SPEC = {
    kinds: Object.keys(KINDS),
    params: Object.keys(PARAMS),
    outputs: Object.keys(OUTPUTS),
    checks: Object.keys(CHECKS),
    mocks: Object.keys(MOCKS),
  };

  const formatError = (e) => {
    if (e === null || typeof e !== 'object' || typeof e.stack !== 'string') return 'Uncaught ' + render(e);
    const head = (e.name || 'Error') + ': ' + e.message;
    const frames = e.stack.split('\n').filter((l) => l.includes(userFile + ':')).slice(0, stackFrames);
    return [head, ...frames.map((l) => '    ' + l.trim())].join('\n');
  };

  const labels = () => (suite.kind === 'design' ? DESIGN_LABELS : suite.inputs);

  const describeCase = (index) => {
    const c = suite.cases[index];
    const input = labels().map((name, i) => [name, clip(JSON.stringify(c.in[i]))]);
    return { case: index + 1, example: c.example === true, input, expected: clip(render(c.out === undefined ? c.in[0] : c.out)) };
  };

  function run(index, entries) {
    inputNodes = new Set();
    const c = suite.cases[index];
    const raw = JSON.parse(JSON.stringify(c.in));
    const base = describeCase(index);
    let outcome;
    try {
      outcome = KINDS[suite.kind](c, entries);
    } catch (e) {
      const error = e instanceof Rejection ? e.message : formatError(e);
      return { pass: false, failure: { ...base, got: null, difference: null, error } };
    }
    const check = CHECKS[suite.check || 'exact'];
    const pass = outcome.perOp
      ? outcome.got.length === outcome.expected.length && outcome.got.every((v, k) => check(v, outcome.expected[k], raw))
      : check(outcome.got, outcome.expected, raw);
    if (pass) return { pass, failure: null };
    const checkName = suite.check || 'exact';
    const ops = outcome.perOp ? c.in[0] : null;
    const diff = describeDifference(checkName, outcome.expected, outcome.got, raw, ops);
    const expected = clipAround(render(outcome.expected), diff && diff.expAt);
    const got = clipAround(render(outcome.got), diff && diff.gotAt);
    return { pass, failure: { ...base, expected, got, difference: diff && diff.text, error: null } };
  }

  return { run, describeCase, SPEC };
}

const IDENT = /^[A-Za-z_$][\w$]*$/;

function validateSuite(suite, SPEC) {
  const fail = (msg) => { throw new Error('Invalid test suite: ' + msg); };
  const isIndex = (n, len) => Number.isInteger(n) && n >= 0 && n < len;
  if (!SPEC.kinds.includes(suite.kind)) fail('unknown kind ' + JSON.stringify(suite.kind));
  const check = suite.check === undefined ? 'exact' : suite.check;
  if (!SPEC.checks.includes(check)) fail('unknown check ' + JSON.stringify(check));
  const entries = suite.kind === 'codec' ? suite.entry : [suite.entry];
  if (!Array.isArray(entries) || entries.length !== (suite.kind === 'codec' ? 2 : 1) || !entries.every((e) => typeof e === 'string' && IDENT.test(e))) {
    fail('bad entry ' + JSON.stringify(suite.entry));
  }
  if (!Array.isArray(suite.cases) || suite.cases.length === 0) fail('no cases');
  if (suite.kind !== 'design' && !(Array.isArray(suite.inputs) && suite.inputs.every((s) => typeof s === 'string'))) {
    fail('inputs must be an array of names');
  }
  const nIn = suite.kind === 'design' ? 2 : suite.inputs.length;
  if (suite.kind === 'function') {
    if (suite.params !== null && suite.params !== undefined) {
      if (!Array.isArray(suite.params)) fail('params must be null or an array');
      suite.params.forEach((spec, i) => {
        const isJson = spec === null || spec === 'json';
        if (!isJson && (spec === null || typeof spec !== 'object' || Object.keys(spec).length !== 1)) fail('bad param ' + JSON.stringify(spec));
        const name = isJson ? 'json' : Object.keys(spec)[0];
        if (!SPEC.params.includes(name)) fail('unknown param ' + JSON.stringify(spec));
        const ref = isJson ? i : spec[name];
        const pair = name === 'listCycle' || name === 'treeNode';
        const ok = pair ? Array.isArray(ref) && ref.length === 2 && ref.every((r) => isIndex(r, nIn)) : isIndex(ref, nIn);
        if (!ok) fail('param ' + JSON.stringify(spec) + ' refers to a missing input');
      });
    }
    const out = suite.output === undefined ? 'json' : suite.output;
    const outName = out === null || typeof out !== 'object' ? out : Object.keys(out)[0];
    if (!SPEC.outputs.includes(outName) || (outName === 'arg') !== (typeof out === 'object')) fail('unknown output ' + JSON.stringify(out));
    if (outName === 'arg' && !Number.isInteger(out.arg)) fail('output arg must be an argument index');
  }
  if (suite.kind === 'interactive') {
    if (!SPEC.mocks.includes(suite.mock)) fail('unknown mock ' + JSON.stringify(suite.mock));
    if (!Number.isInteger(suite.maxCalls) || suite.maxCalls < 1) fail('maxCalls must be a positive integer');
  }
  suite.cases.forEach((c, i) => {
    const at = 'case ' + (i + 1) + ': ';
    if (c === null || typeof c !== 'object' || !Array.isArray(c.in)) fail(at + '"in" must be an array');
    const extra = Object.keys(c).filter((k) => !['in', 'out', 'example'].includes(k));
    if (extra.length) fail(at + 'unknown field ' + extra[0]);
    if (c.in.length !== nIn) fail(at + 'expected ' + nIn + ' inputs, found ' + c.in.length);
    if (suite.kind === 'codec' ? 'out' in c : !('out' in c)) fail(at + (suite.kind === 'codec' ? 'codec cases have no "out"' : 'missing "out"'));
    if (suite.kind === 'design') {
      const [ops, args] = c.in;
      if (!Array.isArray(ops) || !Array.isArray(args) || ops.length !== args.length || !Array.isArray(c.out) || c.out.length !== ops.length) {
        fail(at + 'design case needs equal-length operations, arguments and out');
      }
      if (ops[0] !== suite.entry || ops.slice(1).some((o) => typeof o !== 'string' || !IDENT.test(o)) || !args.every(Array.isArray)) {
        fail(at + 'design case must start with ' + suite.entry + ' and list method names with argument arrays');
      }
    }
  });
}

function report(obj) {
  process.stdout.write(JSON.stringify(obj) + '\n');
}

function locate(e, file) {
  const lines = String(e.stack || '').split('\n');
  const frame = lines.find((l) => l.includes(file + ':'));
  if (!frame) return '';
  const m = frame.match(new RegExp(file.replace(/[.$]/g, '\\$&') + ':(\\d+)(?::(\\d+))?'));
  if (!m) return '';
  let col = m[2];
  if (col === undefined) {
    const caret = lines.find((l) => /^\s*\^+\s*$/.test(l));
    if (caret) col = String(caret.indexOf('^') + 1);
  }
  return ' (' + file + ':' + m[1] + (col ? ':' + col : '') + ')';
}

function main() {
  const userPath = process.argv[2];
  const fileName = SUITE.slug + '.js';
  let logs = [];
  const hostLog = (args) => {
    if (logs.length < LOG_LINES) {
      const line = util.format(...args);
      logs.push(line.length > LOG_LINE_CHARS ? line.slice(0, LOG_LINE_CHARS - 1) + '…' : line);
    }
  };

  const ctx = vm.createContext({});
  const createLib = vm.runInContext('(' + inContextLib.toString() + ')', ctx, { filename: 'grind-harness.js' });
  const lib = createLib(JSON.stringify(SUITE), hostLog, fileName, VALUE_CHARS, STACK_FRAMES);
  Object.defineProperty(ctx, '__grind', { value: lib, enumerable: false, writable: false, configurable: false });

  try {
    validateSuite(SUITE, lib.SPEC);
  } catch (e) {
    return report({ status: 'load_error', message: e.message });
  }

  let source;
  try {
    source = fs.readFileSync(userPath, 'utf8');
  } catch (e) {
    return report({ status: 'load_error', message: 'Cannot read ' + userPath + ': ' + (e.code || e.message) });
  }

  try {
    new vm.Script(source, { filename: fileName }).runInContext(ctx, { timeout: CASE_TIMEOUT_MS });
  } catch (e) {
    if (e && e.code === 'ERR_SCRIPT_EXECUTION_TIMEOUT') {
      return report({ status: 'load_error', message: 'Timed out after ' + CASE_TIMEOUT_MS / 1000 + 's while loading ' + fileName });
    }
    const name = e && e.name ? e.name : 'Error';
    return report({ status: 'load_error', message: name + ': ' + (e && e.message) + locate(e, fileName) });
  }

  const names = SUITE.kind === 'codec' ? SUITE.entry : [SUITE.entry];
  for (const name of names) {
    const type = vm.runInContext('typeof ' + name, ctx);
    if (type === 'undefined') {
      return report({ status: 'load_error', message: name + ' is not defined. Keep the starter\'s function name.' });
    }
    if (type !== 'function') {
      return report({ status: 'load_error', message: name + ' is a ' + type + ', not a function. Keep the starter\'s function name.' });
    }
  }
  const entries = '[' + names.join(',') + ']';

  const total = SUITE.cases.length;
  let passed = 0;
  let failure = null;
  let stoppedAt = null;
  for (let i = 0; i < total; i++) {
    logs = [];
    let result;
    try {
      result = vm.runInContext('__grind.run(' + i + ',' + entries + ')', ctx, { timeout: CASE_TIMEOUT_MS, filename: 'grind-harness.js' });
    } catch (e) {
      if (!(e && e.code === 'ERR_SCRIPT_EXECUTION_TIMEOUT')) throw e;
      const base = vm.runInContext('__grind.describeCase(' + i + ')', ctx);
      failure = failure || { ...base, input: Array.from(base.input, (p) => [p[0], p[1]]), got: null, difference: null, error: null, timedOut: true, logs };
      stoppedAt = i + 1;
      break;
    }
    if (result.pass) {
      passed++;
    } else if (!failure) {
      const f = result.failure;
      failure = {
        case: f.case,
        example: f.example,
        input: Array.from(f.input, (p) => [p[0], p[1]]),
        expected: f.expected,
        got: f.got,
        difference: f.difference,
        error: f.error,
        timedOut: false,
        logs,
      };
    }
  }
  report(failure ? { status: 'fail', passed, total, stoppedAt, failure } : { status: 'pass', total });
}

main();
