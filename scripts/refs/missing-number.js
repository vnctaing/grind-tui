var missingNumber = function(nums) {
    const n = nums.length;
    let missing = (n * (n + 1)) / 2;
    for (const num of nums) missing -= num;
    return missing;
};
