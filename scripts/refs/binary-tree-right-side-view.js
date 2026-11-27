var rightSideView = function(root) {
    const out = [];
    let level = root ? [root] : [];
    while (level.length) {
        out.push(level[level.length - 1].val);
        const next = [];
        for (const node of level) {
            if (node.left) next.push(node.left);
            if (node.right) next.push(node.right);
        }
        level = next;
    }
    return out;
};
