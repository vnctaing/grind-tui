var longestIncreasingPath = function(matrix) {
    const m = matrix.length;
    const n = matrix[0].length;
    const memo = Array.from({ length: m }, () => new Array(n).fill(0));
    const dfs = (i, j) => {
        if (memo[i][j]) return memo[i][j];
        let best = 1;
        for (const [di, dj] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
            const ni = i + di;
            const nj = j + dj;
            if (ni < 0 || nj < 0 || ni >= m || nj >= n) continue;
            if (matrix[ni][nj] > matrix[i][j]) best = Math.max(best, 1 + dfs(ni, nj));
        }
        memo[i][j] = best;
        return best;
    };
    let answer = 0;
    for (let i = 0; i < m; i++) {
        for (let j = 0; j < n; j++) answer = Math.max(answer, dfs(i, j));
    }
    return answer;
};
