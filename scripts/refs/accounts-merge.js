var accountsMerge = function(accounts) {
    const owner = new Map();
    const adj = new Map();
    const link = (a, b) => {
        if (!adj.has(a)) adj.set(a, []);
        adj.get(a).push(b);
    };
    for (const [name, ...emails] of accounts) {
        for (const email of emails) {
            owner.set(email, name);
            link(email, emails[0]);
            link(emails[0], email);
        }
    }
    const seen = new Set();
    const result = [];
    for (const email of owner.keys()) {
        if (seen.has(email)) continue;
        seen.add(email);
        const group = [];
        const stack = [email];
        while (stack.length) {
            const cur = stack.pop();
            group.push(cur);
            for (const next of adj.get(cur)) {
                if (!seen.has(next)) {
                    seen.add(next);
                    stack.push(next);
                }
            }
        }
        result.push([owner.get(email), ...group.sort()]);
    }
    return result;
};
