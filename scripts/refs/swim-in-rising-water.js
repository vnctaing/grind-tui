var swimInWater = function(grid) {
    const n = grid.length;
    const parent = Array.from({ length: n * n }, (_, i) => i);
    const find = (x) => (parent[x] === x ? x : (parent[x] = find(parent[x])));
    const added = new Array(n * n).fill(false);
    const cells = [];
    for (let i = 0; i < n; i++) {
        for (let j = 0; j < n; j++) cells.push([grid[i][j], i, j]);
    }
    cells.sort((a, b) => a[0] - b[0]);
    for (const [t, i, j] of cells) {
        const id = i * n + j;
        added[id] = true;
        for (const [di, dj] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
            const ni = i + di;
            const nj = j + dj;
            if (ni < 0 || nj < 0 || ni >= n || nj >= n) continue;
            const nid = ni * n + nj;
            if (added[nid]) parent[find(nid)] = find(id);
        }
        if (find(0) === find(n * n - 1)) return t;
    }
    return -1;
};
