var plusOne = function(digits) {
    const out = digits.slice();
    for (let i = out.length - 1; i >= 0; i--) {
        if (out[i] < 9) {
            out[i]++;
            return out;
        }
        out[i] = 0;
    }
    return [1, ...out];
};
