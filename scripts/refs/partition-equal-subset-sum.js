var canPartition = function(nums) {
    const total = nums.reduce((sum, n) => sum + n, 0);
    if (total % 2 !== 0) return false;
    const target = total / 2;
    const reachable = new Array(target + 1).fill(false);
    reachable[0] = true;
    for (const n of nums) {
        for (let sum = target; sum >= n; sum--) {
            if (reachable[sum - n]) reachable[sum] = true;
        }
    }
    return reachable[target];
};
