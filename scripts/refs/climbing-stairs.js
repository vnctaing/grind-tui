var climbStairs = function(n) {
    let ways = 1;
    let previous = 1;
    for (let step = 2; step <= n; step++) {
        const next = ways + previous;
        previous = ways;
        ways = next;
    }
    return ways;
};
