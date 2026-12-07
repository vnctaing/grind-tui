var WordDictionary = function() {
    this.root = {};
};

WordDictionary.prototype.addWord = function(word) {
    let node = this.root;
    for (const ch of word) {
        if (!node[ch]) node[ch] = {};
        node = node[ch];
    }
    node.end = true;
};

WordDictionary.prototype.search = function(word) {
    const walk = (node, i) => {
        if (!node) return false;
        if (i === word.length) return node.end === true;
        const ch = word[i];
        if (ch === '.') {
            for (const key of Object.keys(node)) {
                if (key !== 'end' && walk(node[key], i + 1)) return true;
            }
            return false;
        }
        return walk(node[ch], i + 1);
    };
    return walk(this.root, 0);
};
