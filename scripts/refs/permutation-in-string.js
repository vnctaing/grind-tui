var checkInclusion = function(s1, s2) {
    if (s1.length > s2.length) return false;
    const need = new Array(26).fill(0);
    const have = new Array(26).fill(0);
    for (let i = 0; i < s1.length; i++) need[s1.charCodeAt(i) - 97]++;
    for (let i = 0; i < s2.length; i++) {
        have[s2.charCodeAt(i) - 97]++;
        if (i >= s1.length) have[s2.charCodeAt(i - s1.length) - 97]--;
        if (i >= s1.length - 1 && have.every((c, k) => c === need[k])) return true;
    }
    return false;
};
