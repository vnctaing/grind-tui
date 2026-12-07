var eraseOverlapIntervals = function(intervals) {
    const sorted = intervals.slice().sort((a, b) => a[1] - b[1]);
    let kept = 0;
    let end = -Infinity;
    for (const [start, stop] of sorted) {
        if (start >= end) {
            kept++;
            end = stop;
        }
    }
    return intervals.length - kept;
};
