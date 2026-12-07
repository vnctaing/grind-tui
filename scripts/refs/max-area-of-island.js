var maxAreaOfIsland = function(grid) {
    let best = 0;
    for (let r = 0; r < grid.length; r++) {
        for (let c = 0; c < grid[r].length; c++) {
            if (grid[r][c] !== 1) continue;
            let area = 0;
            const stack = [[r, c]];
            grid[r][c] = 0;
            while (stack.length > 0) {
                const [i, j] = stack.pop();
                area++;
                for (const [di, dj] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
                    const ni = i + di;
                    const nj = j + dj;
                    if (ni < 0 || ni >= grid.length || nj < 0 || nj >= grid[ni].length) continue;
                    if (grid[ni][nj] !== 1) continue;
                    grid[ni][nj] = 0;
                    stack.push([ni, nj]);
                }
            }
            best = Math.max(best, area);
        }
    }
    return best;
};
