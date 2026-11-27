var canConstruct = function(ransomNote, magazine) {
    const counts = new Array(26).fill(0);
    for (const ch of magazine) {
        counts[ch.charCodeAt(0) - 97]++;
    }
    for (const ch of ransomNote) {
        const index = ch.charCodeAt(0) - 97;
        if (counts[index] === 0) return false;
        counts[index]--;
    }
    return true;
};
