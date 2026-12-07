var combinationSum2 = function(candidates, target) {
    const sorted = candidates.slice().sort((a, b) => a - b);
    const out = [];
    const path = [];
    const dfs = (start, remaining) => {
        if (remaining === 0) {
            out.push(path.slice());
            return;
        }
        for (let i = start; i < sorted.length; i++) {
            if (i > start && sorted[i] === sorted[i - 1]) continue;
            if (sorted[i] > remaining) break;
            path.push(sorted[i]);
            dfs(i + 1, remaining - sorted[i]);
            path.pop();
        }
    };
    dfs(0, target);
    return out;
};
