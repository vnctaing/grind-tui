var characterReplacement = function(s, k) {
    const counts = new Array(26).fill(0);
    let left = 0;
    let maxCount = 0;
    let best = 0;
    for (let right = 0; right < s.length; right++) {
        const idx = s.charCodeAt(right) - 65;
        counts[idx]++;
        maxCount = Math.max(maxCount, counts[idx]);
        while (right - left + 1 - maxCount > k) {
            counts[s.charCodeAt(left) - 65]--;
            left++;
        }
        best = Math.max(best, right - left + 1);
    }
    return best;
};
