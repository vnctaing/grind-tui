var networkDelayTime = function(times, n, k) {
    const adj = Array.from({ length: n + 1 }, () => []);
    for (const [u, v, w] of times) adj[u].push([v, w]);
    const dist = Array(n + 1).fill(Infinity);
    const done = Array(n + 1).fill(false);
    dist[k] = 0;
    for (let step = 0; step < n; step++) {
        let u = -1;
        for (let i = 1; i <= n; i++) {
            if (!done[i] && (u === -1 || dist[i] < dist[u])) u = i;
        }
        if (u === -1 || dist[u] === Infinity) break;
        done[u] = true;
        for (const [v, w] of adj[u]) {
            if (dist[u] + w < dist[v]) dist[v] = dist[u] + w;
        }
    }
    const worst = Math.max(...dist.slice(1));
    return worst === Infinity ? -1 : worst;
};
