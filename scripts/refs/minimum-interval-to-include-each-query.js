var minInterval = function(intervals, queries) {
    return queries.map((q) => {
        let best = -1;
        for (const [left, right] of intervals) {
            if (left <= q && q <= right) {
                const size = right - left + 1;
                if (best === -1 || size < best) best = size;
            }
        }
        return best;
    });
};
