var updateMatrix = function(mat) {
    const m = mat.length;
    const n = mat[0].length;
    const dist = mat.map((row) => row.map((v) => (v === 0 ? 0 : -1)));
    const queue = [];
    for (let r = 0; r < m; r++) {
        for (let c = 0; c < n; c++) {
            if (dist[r][c] === 0) queue.push([r, c]);
        }
    }
    const steps = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    for (let head = 0; head < queue.length; head++) {
        const [r, c] = queue[head];
        for (const [dr, dc] of steps) {
            const nr = r + dr;
            const nc = c + dc;
            if (nr < 0 || nr >= m || nc < 0 || nc >= n) continue;
            if (dist[nr][nc] !== -1) continue;
            dist[nr][nc] = dist[r][c] + 1;
            queue.push([nr, nc]);
        }
    }
    return dist;
};
