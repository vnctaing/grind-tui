var lastStoneWeight = function(stones) {
    const sorted = [...stones].sort((a, b) => a - b);
    while (sorted.length > 1) {
        const y = sorted.pop();
        const x = sorted.pop();
        if (y !== x) {
            const d = y - x;
            let k = sorted.length;
            while (k > 0 && sorted[k - 1] > d) k--;
            sorted.splice(k, 0, d);
        }
    }
    return sorted.length ? sorted[0] : 0;
};
