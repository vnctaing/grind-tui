var findItinerary = function(tickets) {
    const graph = {};
    for (const [from, to] of tickets) {
        if (!graph[from]) graph[from] = [];
        graph[from].push(to);
    }
    for (const from of Object.keys(graph)) graph[from].sort().reverse();
    const route = [];
    const visit = (airport) => {
        const next = graph[airport];
        while (next && next.length) visit(next.pop());
        route.push(airport);
    };
    visit('JFK');
    return route.reverse();
};
