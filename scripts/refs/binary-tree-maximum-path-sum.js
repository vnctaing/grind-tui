var maxPathSum = function(root) {
    let best = -Infinity;
    const bestDown = (node) => {
        if (node === null) return 0;
        const left = Math.max(bestDown(node.left), 0);
        const right = Math.max(bestDown(node.right), 0);
        best = Math.max(best, node.val + left + right);
        return node.val + Math.max(left, right);
    };
    bestDown(root);
    return best;
};
