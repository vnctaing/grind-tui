var maxProduct = function(nums) {
    let best = nums[0];
    let low = nums[0];
    let high = nums[0];
    for (let i = 1; i < nums.length; i++) {
        const x = nums[i];
        const a = x * low;
        const b = x * high;
        low = Math.min(x, a, b);
        high = Math.max(x, a, b);
        best = Math.max(best, high);
    }
    return best;
};
