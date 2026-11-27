/**
 * @param {string} s
 * @param {string} p
 * @return {number[]}
 */
var findAnagrams = function(s, p) {
    const result = [];
    if (p.length > s.length) return result;
    const need = new Array(26).fill(0);
    const window = new Array(26).fill(0);
    const code = (ch) => ch.charCodeAt(0) - 97;
    for (const ch of p) need[code(ch)]++;
    for (let i = 0; i < s.length; i++) {
        window[code(s[i])]++;
        if (i >= p.length) window[code(s[i - p.length])]--;
        if (i >= p.length - 1 && window.every((count, k) => count === need[k])) {
            result.push(i - p.length + 1);
        }
    }
    return result;
};
