var solveNQueens = function(n) {
    const results = [];
    const cols = new Set();
    const diag = new Set();
    const anti = new Set();
    const placed = [];
    const place = (row) => {
        if (row === n) {
            results.push(placed.map((c) => '.'.repeat(c) + 'Q' + '.'.repeat(n - c - 1)));
            return;
        }
        for (let c = 0; c < n; c++) {
            if (cols.has(c) || diag.has(row - c) || anti.has(row + c)) continue;
            cols.add(c); diag.add(row - c); anti.add(row + c);
            placed.push(c);
            place(row + 1);
            placed.pop();
            cols.delete(c); diag.delete(row - c); anti.delete(row + c);
        }
    };
    place(0);
    return results;
};
