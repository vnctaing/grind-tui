/**
 * @param {character[][]} board
 * @param {string} word
 * @return {boolean}
 */
var exist = function(board, word) {
    const rows = board.length;
    const cols = board[0].length;
    const steps = [[1, 0], [-1, 0], [0, 1], [0, -1]];

    const search = (r, c, k) => {
        if (board[r][c] !== word[k]) return false;
        if (k === word.length - 1) return true;
        const cell = board[r][c];
        board[r][c] = '#';
        let found = false;
        for (const [dr, dc] of steps) {
            const nr = r + dr;
            const nc = c + dc;
            if (nr >= 0 && nr < rows && nc >= 0 && nc < cols && search(nr, nc, k + 1)) {
                found = true;
                break;
            }
        }
        board[r][c] = cell;
        return found;
    };

    for (let r = 0; r < rows; r++) {
        for (let c = 0; c < cols; c++) {
            if (search(r, c, 0)) return true;
        }
    }
    return false;
};
