var longestPalindrome = function(s) {
    let start = 0;
    let end = 0;
    const expand = (left, right) => {
        while (left >= 0 && right < s.length && s[left] === s[right]) {
            left--;
            right++;
        }
        return right - left - 1;
    };
    for (let i = 0; i < s.length; i++) {
        const len = Math.max(expand(i, i), expand(i, i + 1));
        if (len > end - start + 1) {
            start = i - Math.floor((len - 1) / 2);
            end = start + len - 1;
        }
    }
    return s.slice(start, end + 1);
};
