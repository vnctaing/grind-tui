var isHappy = function(n) {
    const seen = new Set();
    while (n !== 1 && !seen.has(n)) {
        seen.add(n);
        let next = 0;
        while (n > 0) {
            const digit = n % 10;
            next += digit * digit;
            n = Math.floor(n / 10);
        }
        n = next;
    }
    return n === 1;
};
