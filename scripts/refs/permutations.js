var permute = function(nums) {
    const result = [];
    const used = nums.map(() => false);
    const path = [];
    const build = () => {
        if (path.length === nums.length) {
            result.push(path.slice());
            return;
        }
        for (let i = 0; i < nums.length; i++) {
            if (!used[i]) {
                used[i] = true;
                path.push(nums[i]);
                build();
                path.pop();
                used[i] = false;
            }
        }
    };
    build();
    return result;
};
