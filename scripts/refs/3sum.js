var threeSum = function(nums) {
    const sorted = nums.slice().sort((a, b) => a - b);
    const result = [];
    for (let i = 0; i < sorted.length - 2; i++) {
        if (i > 0 && sorted[i] === sorted[i - 1]) continue;
        let lo = i + 1;
        let hi = sorted.length - 1;
        while (lo < hi) {
            const sum = sorted[i] + sorted[lo] + sorted[hi];
            if (sum < 0) {
                lo++;
            } else if (sum > 0) {
                hi--;
            } else {
                result.push([sorted[i], sorted[lo], sorted[hi]]);
                while (lo < hi && sorted[lo] === sorted[lo + 1]) lo++;
                while (lo < hi && sorted[hi] === sorted[hi - 1]) hi--;
                lo++;
                hi--;
            }
        }
    }
    return result;
};
