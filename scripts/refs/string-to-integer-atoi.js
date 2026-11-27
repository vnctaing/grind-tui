var myAtoi = function(s) {
    const MAX = 2147483647;
    const MIN = -2147483648;
    let i = 0;
    while (i < s.length && s[i] === ' ') i++;
    let sign = 1;
    if (i < s.length && (s[i] === '+' || s[i] === '-')) {
        if (s[i] === '-') sign = -1;
        i++;
    }
    let result = 0;
    while (i < s.length && s[i] >= '0' && s[i] <= '9') {
        result = result * 10 + (s.charCodeAt(i) - 48);
        if (sign * result > MAX) return MAX;
        if (sign * result < MIN) return MIN;
        i++;
    }
    return result === 0 ? 0 : sign * result;
};
