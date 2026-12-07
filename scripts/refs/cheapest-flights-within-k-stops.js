var findCheapestPrice = function(n, flights, src, dst, k) {
    let dist = new Array(n).fill(Infinity);
    dist[src] = 0;
    for (let round = 0; round <= k; round++) {
        const next = dist.slice();
        for (const [from, to, price] of flights) {
            if (dist[from] + price < next[to]) next[to] = dist[from] + price;
        }
        dist = next;
    }
    return dist[dst] === Infinity ? -1 : dist[dst];
};
