var topKFrequent = function(nums, k) {
    const counts = new Map();
    for (const n of nums) counts.set(n, (counts.get(n) || 0) + 1);
    const buckets = Array.from({ length: nums.length + 1 }, () => []);
    for (const [n, c] of counts) buckets[c].push(n);
    const result = [];
    for (let c = buckets.length - 1; c > 0 && result.length < k; c--) {
        for (const n of buckets[c]) {
            if (result.length < k) result.push(n);
        }
    }
    return result;
};
