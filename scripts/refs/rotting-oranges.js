var orangesRotting = function(grid) {
    const g = grid.map((row) => row.slice());
    const m = g.length;
    const n = g[0].length;
    let queue = [];
    let fresh = 0;
    for (let r = 0; r < m; r++) {
        for (let c = 0; c < n; c++) {
            if (g[r][c] === 2) queue.push([r, c]);
            else if (g[r][c] === 1) fresh++;
        }
    }
    let minutes = 0;
    while (queue.length > 0 && fresh > 0) {
        const next = [];
        for (const [r, c] of queue) {
            for (const [dr, dc] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
                const nr = r + dr;
                const nc = c + dc;
                if (nr >= 0 && nr < m && nc >= 0 && nc < n && g[nr][nc] === 1) {
                    g[nr][nc] = 2;
                    fresh--;
                    next.push([nr, nc]);
                }
            }
        }
        queue = next;
        minutes++;
    }
    return fresh === 0 ? minutes : -1;
};
