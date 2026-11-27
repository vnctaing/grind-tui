var cloneGraph = function(node) {
    if (node === null) {
        return null;
    }
    const copies = new Map();
    const clone = function(original) {
        if (copies.has(original)) {
            return copies.get(original);
        }
        const copy = new _Node(original.val);
        copies.set(original, copy);
        copy.neighbors = original.neighbors.map(function(neighbor) {
            return clone(neighbor);
        });
        return copy;
    };
    return clone(node);
};
