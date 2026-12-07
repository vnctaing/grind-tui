var pacificAtlantic = function(heights) {
    const m = heights.length;
    const n = heights[0].length;
    const reach = (starts) => {
        const seen = Array.from({ length: m }, () => new Array(n).fill(false));
        const stack = [];
        for (const [r, c] of starts) {
            if (!seen[r][c]) {
                seen[r][c] = true;
                stack.push([r, c]);
            }
        }
        while (stack.length > 0) {
            const [r, c] = stack.pop();
            for (const [dr, dc] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
                const nr = r + dr;
                const nc = c + dc;
                if (nr < 0 || nc < 0 || nr >= m || nc >= n) continue;
                if (seen[nr][nc] || heights[nr][nc] < heights[r][c]) continue;
                seen[nr][nc] = true;
                stack.push([nr, nc]);
            }
        }
        return seen;
    };
    const pacificStarts = [];
    const atlanticStarts = [];
    for (let r = 0; r < m; r++) {
        pacificStarts.push([r, 0]);
        atlanticStarts.push([r, n - 1]);
    }
    for (let c = 0; c < n; c++) {
        pacificStarts.push([0, c]);
        atlanticStarts.push([m - 1, c]);
    }
    const fromPacific = reach(pacificStarts);
    const fromAtlantic = reach(atlanticStarts);
    const result = [];
    for (let r = 0; r < m; r++) {
        for (let c = 0; c < n; c++) {
            if (fromPacific[r][c] && fromAtlantic[r][c]) result.push([r, c]);
        }
    }
    return result;
};
