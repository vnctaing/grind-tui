var maxProfit = function(prices) {
    let hold = -Infinity;
    let sold = 0;
    let rest = 0;
    for (const price of prices) {
        const prevSold = sold;
        sold = hold + price;
        hold = Math.max(hold, rest - price);
        rest = Math.max(rest, prevSold);
    }
    return Math.max(sold, rest);
};
