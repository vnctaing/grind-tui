var goodNodes = function(root) {
    let count = 0;
    const stack = [[root, -Infinity]];
    while (stack.length) {
        const [node, best] = stack.pop();
        if (node.val >= best) count++;
        const nextBest = Math.max(best, node.val);
        if (node.left) stack.push([node.left, nextBest]);
        if (node.right) stack.push([node.right, nextBest]);
    }
    return count;
};
