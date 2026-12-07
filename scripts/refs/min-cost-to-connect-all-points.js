var minCostConnectPoints = function(points) {
    const n = points.length;
    const dist = new Array(n).fill(Infinity);
    const inTree = new Array(n).fill(false);
    dist[0] = 0;
    let total = 0;
    for (let step = 0; step < n; step++) {
        let best = -1;
        for (let i = 0; i < n; i++) {
            if (!inTree[i] && (best === -1 || dist[i] < dist[best])) best = i;
        }
        inTree[best] = true;
        total += dist[best];
        for (let j = 0; j < n; j++) {
            if (inTree[j]) continue;
            const d = Math.abs(points[best][0] - points[j][0]) + Math.abs(points[best][1] - points[j][1]);
            if (d < dist[j]) dist[j] = d;
        }
    }
    return total;
};
