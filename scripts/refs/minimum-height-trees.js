var findMinHeightTrees = function(n, edges) {
    if (n <= 2) {
        const all = [];
        for (let i = 0; i < n; i++) all.push(i);
        return all;
    }
    const adj = Array.from({ length: n }, () => new Set());
    for (const [a, b] of edges) {
        adj[a].add(b);
        adj[b].add(a);
    }
    let leaves = [];
    for (let i = 0; i < n; i++) {
        if (adj[i].size === 1) leaves.push(i);
    }
    let remaining = n;
    while (remaining > 2) {
        remaining -= leaves.length;
        const next = [];
        for (const leaf of leaves) {
            const [neighbor] = adj[leaf];
            adj[neighbor].delete(leaf);
            if (adj[neighbor].size === 1) next.push(neighbor);
        }
        leaves = next;
    }
    return leaves;
};
