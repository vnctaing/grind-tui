var solve = function(board) {
    const m = board.length;
    const n = board[0].length;
    const stack = [];
    const mark = (r, c) => {
        if (r < 0 || c < 0 || r >= m || c >= n || board[r][c] !== 'O') return;
        board[r][c] = '#';
        stack.push([r, c]);
    };
    for (let r = 0; r < m; r++) {
        mark(r, 0);
        mark(r, n - 1);
    }
    for (let c = 0; c < n; c++) {
        mark(0, c);
        mark(m - 1, c);
    }
    while (stack.length) {
        const [r, c] = stack.pop();
        mark(r - 1, c);
        mark(r + 1, c);
        mark(r, c - 1);
        mark(r, c + 1);
    }
    for (let r = 0; r < m; r++) {
        for (let c = 0; c < n; c++) {
            if (board[r][c] === 'O') board[r][c] = 'X';
            else if (board[r][c] === '#') board[r][c] = 'O';
        }
    }
};
