var jobScheduling = function(startTime, endTime, profit) {
    const jobs = startTime.map((start, i) => [start, endTime[i], profit[i]]);
    jobs.sort((a, b) => a[1] - b[1]);
    const ends = jobs.map((job) => job[1]);
    const best = new Array(jobs.length + 1).fill(0);
    for (let i = 1; i <= jobs.length; i++) {
        const [start, , value] = jobs[i - 1];
        let lo = 0;
        let hi = i - 1;
        while (lo < hi) {
            const mid = (lo + hi) >> 1;
            if (ends[mid] <= start) lo = mid + 1;
            else hi = mid;
        }
        best[i] = Math.max(best[i - 1], value + best[lo]);
    }
    return best[jobs.length];
};
