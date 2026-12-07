var findTargetSumWays = function(nums, target) {
    let ways = new Map([[0, 1]]);
    for (const num of nums) {
        const next = new Map();
        for (const [sum, count] of ways) {
            next.set(sum + num, (next.get(sum + num) || 0) + count);
            next.set(sum - num, (next.get(sum - num) || 0) + count);
        }
        ways = next;
    }
    return ways.get(target) || 0;
};
