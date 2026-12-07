var numDecodings = function(s) {
    let prev = 1;
    let cur = s[0] === '0' ? 0 : 1;
    for (let i = 1; i < s.length; i++) {
        let next = 0;
        if (s[i] !== '0') next += cur;
        const pair = Number(s.slice(i - 1, i + 1));
        if (s[i - 1] !== '0' && pair >= 10 && pair <= 26) next += prev;
        prev = cur;
        cur = next;
    }
    return cur;
};
