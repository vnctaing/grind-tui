var reverse = function(x) {
    const sign = x < 0 ? -1 : 1;
    const digits = String(Math.abs(x)).split('').reverse().join('');
    const r = sign * Number(digits);
    if (r > 2147483647 || r < -2147483648) return 0;
    return r;
};
