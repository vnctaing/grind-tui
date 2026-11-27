var leastInterval = function(tasks, n) {
    const counts = new Map();
    for (const task of tasks) counts.set(task, (counts.get(task) || 0) + 1);
    let maxCount = 0;
    for (const count of counts.values()) maxCount = Math.max(maxCount, count);
    let maxTies = 0;
    for (const count of counts.values()) {
        if (count === maxCount) maxTies++;
    }
    return Math.max(tasks.length, (maxCount - 1) * (n + 1) + maxTies);
};
