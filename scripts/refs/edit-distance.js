var minDistance = function(word1, word2) {
    const m = word1.length;
    const n = word2.length;
    let prev = Array.from({ length: n + 1 }, (_, j) => j);
    for (let i = 1; i <= m; i++) {
        const cur = [i];
        for (let j = 1; j <= n; j++) {
            if (word1[i - 1] === word2[j - 1]) {
                cur[j] = prev[j - 1];
            } else {
                cur[j] = 1 + Math.min(prev[j - 1], prev[j], cur[j - 1]);
            }
        }
        prev = cur;
    }
    return prev[n];
};
