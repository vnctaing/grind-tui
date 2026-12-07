var rob = function(nums) {
    if (nums.length === 1) return nums[0];
    const robLine = (lo, hi) => {
        let prev = 0;
        let curr = 0;
        for (let i = lo; i <= hi; i++) {
            const next = Math.max(curr, prev + nums[i]);
            prev = curr;
            curr = next;
        }
        return curr;
    };
    return Math.max(robLine(0, nums.length - 2), robLine(1, nums.length - 1));
};
