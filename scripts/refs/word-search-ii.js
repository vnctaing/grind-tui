var findWords = function(board, words) {
    const root = {};
    for (const word of words) {
        let node = root;
        for (const ch of word) {
            if (!node[ch]) node[ch] = {};
            node = node[ch];
        }
        node.word = word;
    }
    const rows = board.length;
    const cols = board[0].length;
    const found = [];
    const search = (r, c, parent) => {
        const ch = board[r][c];
        const node = parent[ch];
        if (!node) return;
        if (node.word) {
            found.push(node.word);
            node.word = null;
        }
        board[r][c] = '#';
        if (r > 0) search(r - 1, c, node);
        if (r < rows - 1) search(r + 1, c, node);
        if (c > 0) search(r, c - 1, node);
        if (c < cols - 1) search(r, c + 1, node);
        board[r][c] = ch;
    };
    for (let r = 0; r < rows; r++) {
        for (let c = 0; c < cols; c++) search(r, c, root);
    }
    return found;
};
