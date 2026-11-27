var diameterOfBinaryTree = function(root) {
    let best = 0;
    const depth = (node) => {
        if (node === null) return 0;
        const left = depth(node.left);
        const right = depth(node.right);
        best = Math.max(best, left + right);
        return 1 + Math.max(left, right);
    };
    depth(root);
    return best;
};
