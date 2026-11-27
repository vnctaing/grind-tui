var ladderLength = function(beginWord, endWord, wordList) {
    const words = new Set(wordList);
    if (!words.has(endWord)) return 0;
    const queue = [beginWord];
    const dist = new Map([[beginWord, 1]]);
    for (let q = 0; q < queue.length; q++) {
        const word = queue[q];
        if (word === endWord) return dist.get(word);
        const chars = word.split('');
        for (let i = 0; i < chars.length; i++) {
            const original = chars[i];
            for (let c = 97; c <= 122; c++) {
                chars[i] = String.fromCharCode(c);
                const next = chars.join('');
                if (words.has(next) && !dist.has(next)) {
                    dist.set(next, dist.get(word) + 1);
                    queue.push(next);
                }
            }
            chars[i] = original;
        }
    }
    return 0;
};
