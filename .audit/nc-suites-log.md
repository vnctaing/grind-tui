# NeetCode suites run log (2026-12-07)
- b04: 5/6 PASS; copy-list-with-random-pointer BLOCKED (harness has no next+random list type).
- b01: 7/7 PASS. Note: interleaving-string catalog statement text looks wrong vs its examples (reported by b01; catalog untouched).
- b07: 5/6 PASS; n-queens FAIL gate (only n=1..9 legal; n>=8 output exceeds 4096-byte case cap) -> 7 cases n=1..7. Tooling unit: allow a smaller case count when the whole input domain that fits is covered.
- b10: 6/6 PASS (number-of-1-bits scaffold rebuilt by hand from its examples; recheck in review).
- b11: 6/6 PASS. course-schedule-ii uses exact; valid alternate topological orders would fail -> tooling unit: "topological order" check mode.
- b02: 5/6 PASS; reorder-list BLOCKED: harness `arg` output on a ListNode argument throws "Unsupported return value: ListNode" -> tooling unit. Ref saved at scratchpad/nc/reorder-list-ref.js.
- b08: 6/6 PASS.
- b03: 6/6 PASS.
- b06: 6/6 PASS.
- b05: 5/6 PASS; combination-sum-ii FAIL gate 2: tests.mjs OUTPUT_RE (line 31) misparses multi-line 'Output:' blocks -> tooling unit. Suite (16 cases) + ref written.
- b14: 5/6 PASS; kth-largest-element-in-a-stream FAIL gate 2: DESIGN_OUTPUT_RE needs Output on its own line, this statement has '**Output:** [..]' inline -> tooling unit. Suite (16 cases) + ref written. Jev answered no on 5 PASS transcripts; executor overruled with the check output.
- b09: 5/6 PASS; generate-parentheses FAIL gate 3: n=1..6 only fit the 4096-byte cap (6 cases) -> same tooling item as n-queens (small exhaustive domain).
- b12: 6/6 PASS.
- b13: 6/6 PASS.
## Review findings
- r1: course-schedule-ii WRONG check (already in tooling item 3). jump-game WEAK: full-jump greedy passes; add [2,5,0,0] -> true. Polish: house-robber greedy caught only by large case; add [2,3,2] -> 4.
- r4: subtree-of-another-tree WEAK: add {"in":[[12],[2]],"out":false}. decode-ways WEAK: add "27"->1, "127"->2. Polish: min-cost-to-connect small two-cluster case.
- r3: same-tree WEAK: add p=[2,1], q=[1,null,2] -> false. interleaving-string WEAK: add ["a","","aa"]->false, ["ab","c","abcc"]->false. design-twitter WEAK: post(1,5),post(1,3),getNewsFeed(1)->[3,5]; post(1,5),follow(1,1),getNewsFeed(1)->[5]. Wrong solutions: scratchpad/review-3, review-4.
- r2: redundant-connection WEAK: add [[[1,2],[2,3],[1,3],[3,4],[4,5]]] -> [1,3]. target-sum WEAK: add [[1],-3]->0, [[1],-5]->0. Wrong solutions: scratchpad/review-2.
- r8: 9/9 ok, 27/27 wrong solutions rejected.
- r5: count-good-nodes WEAK: add [[3,1,null,2]] -> 1. merge-triplets WEAK: add [[[3,1,2],[1,3,9]],[3,3,2]] -> false. network-delay-time WRONG: case 6 and the last two large cases repeat (u,v) pairs, forbidden by constraints; remove duplicates. Files: scratchpad/review-5.
- r7: remove-nth-node WEAK: add [[1,2,1],1] -> [1,2]. permutation-in-string: last case has uppercase Q (constraint: lowercase) -> replace with lowercase (polish, cheap, fix). Polish: valid-parenthesis-string add "**((" -> false. Files: scratchpad/review-7.
- r6: powx-n WEAK: add [2,-2147483648] -> 0. longest-increasing-subsequence WEAK: add [[1,2,3,0]] -> 3. Files: scratchpad/review-6.
## Fix round (fresh executor): 15 slugs, correctness only. Polish listed, not fixed: house-robber small greedy case, min-cost-to-connect small cluster case, valid-parenthesis-string "**((".
## Tooling review (d75e00d): pass, no correctness/data-loss/crash. Polish not fixed: randomList doesn't reject a solution that mutates the input's random pointers; randomList suite lacks a "reuse one input node with val 1, random null" case; exhaustive gap check doesn't force starting at the smallest input (examples mostly cover it).
