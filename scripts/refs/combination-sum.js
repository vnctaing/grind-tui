var combinationSum = function(candidates, target) {
    const result = [];
    const path = [];
    const visit = (start, remaining) => {
        if (remaining === 0) {
            result.push(path.slice());
            return;
        }
        for (let i = start; i < candidates.length; i++) {
            if (candidates[i] <= remaining) {
                path.push(candidates[i]);
                visit(i, remaining - candidates[i]);
                path.pop();
            }
        }
    };
    visit(0, target);
    return result;
};
