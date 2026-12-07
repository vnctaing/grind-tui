var isSubtree = function(root, subRoot) {
    const same = (a, b) => {
        if (a === null || b === null) return a === b;
        return a.val === b.val && same(a.left, b.left) && same(a.right, b.right);
    };
    const find = (node) => node !== null && (same(node, subRoot) || find(node.left) || find(node.right));
    return find(root);
};
