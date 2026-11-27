var Trie = function() {
    this.root = { children: new Map(), isWord: false };
};

Trie.prototype.insert = function(word) {
    let node = this.root;
    for (const ch of word) {
        if (!node.children.has(ch)) {
            node.children.set(ch, { children: new Map(), isWord: false });
        }
        node = node.children.get(ch);
    }
    node.isWord = true;
};

Trie.prototype.find = function(s) {
    let node = this.root;
    for (const ch of s) {
        node = node.children.get(ch);
        if (node === undefined) {
            return null;
        }
    }
    return node;
};

Trie.prototype.search = function(word) {
    const node = this.find(word);
    return node !== null && node.isWord;
};

Trie.prototype.startsWith = function(prefix) {
    return this.find(prefix) !== null;
};
