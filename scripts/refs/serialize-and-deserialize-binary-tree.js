var serialize = function(root) {
    const parts = [];
    const walk = function(node) {
        if (node === null) {
            parts.push('#');
            return;
        }
        parts.push(String(node.val));
        walk(node.left);
        walk(node.right);
    };
    walk(root);
    return parts.join(',');
};

var deserialize = function(data) {
    const tokens = data.split(',');
    let pos = 0;
    const build = function() {
        const token = tokens[pos];
        pos++;
        if (token === '#') {
            return null;
        }
        const node = new TreeNode(Number(token));
        node.left = build();
        node.right = build();
        return node;
    };
    return build();
};
