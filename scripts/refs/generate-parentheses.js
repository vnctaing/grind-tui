var generateParenthesis = function(n) {
    const out = [];
    const build = (cur, open, close) => {
        if (cur.length === 2 * n) {
            out.push(cur);
            return;
        }
        if (open < n) build(cur + '(', open + 1, close);
        if (close < open) build(cur + ')', open, close + 1);
    };
    build('', 0, 0);
    return out;
};
