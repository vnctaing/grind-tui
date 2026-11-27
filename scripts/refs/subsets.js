var subsets = function(nums) {
    const result = [];
    const path = [];
    const backtrack = (start) => {
        result.push(path.slice());
        for (let i = start; i < nums.length; i++) {
            path.push(nums[i]);
            backtrack(i + 1);
            path.pop();
        }
    };
    backtrack(0);
    return result;
};
