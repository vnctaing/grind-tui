var subsetsWithDup = function(nums) {
    const sorted = nums.slice().sort((a, b) => a - b);
    const result = [];
    const path = [];
    const visit = (start) => {
        result.push(path.slice());
        for (let i = start; i < sorted.length; i++) {
            if (i > start && sorted[i] === sorted[i - 1]) continue;
            path.push(sorted[i]);
            visit(i + 1);
            path.pop();
        }
    };
    visit(0);
    return result;
};
