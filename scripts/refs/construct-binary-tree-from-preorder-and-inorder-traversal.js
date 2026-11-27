var buildTree = function(preorder, inorder) {
    const index = new Map();
    inorder.forEach((v, i) => index.set(v, i));
    let pre = 0;
    const build = (lo, hi) => {
        if (lo > hi) return null;
        const val = preorder[pre++];
        const mid = index.get(val);
        const node = new TreeNode(val);
        node.left = build(lo, mid - 1);
        node.right = build(mid + 1, hi);
        return node;
    };
    return build(0, inorder.length - 1);
};
