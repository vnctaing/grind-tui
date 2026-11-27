var numIslands = function(grid) {
    const m = grid.length;
    const n = grid[0].length;
    const seen = grid.map((row) => row.map(() => false));
    let count = 0;
    for (let r = 0; r < m; r++) {
        for (let c = 0; c < n; c++) {
            if (grid[r][c] === '1' && !seen[r][c]) {
                count++;
                const stack = [[r, c]];
                seen[r][c] = true;
                while (stack.length > 0) {
                    const [y, x] = stack.pop();
                    const next = [[y + 1, x], [y - 1, x], [y, x + 1], [y, x - 1]];
                    for (const [ny, nx] of next) {
                        if (ny >= 0 && ny < m && nx >= 0 && nx < n && grid[ny][nx] === '1' && !seen[ny][nx]) {
                            seen[ny][nx] = true;
                            stack.push([ny, nx]);
                        }
                    }
                }
            }
        }
    }
    return count;
};
