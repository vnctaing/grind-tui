var isNStraightHand = function(hand, groupSize) {
    if (hand.length % groupSize !== 0) return false;
    const counts = new Map();
    for (const card of hand) counts.set(card, (counts.get(card) || 0) + 1);
    const keys = [...counts.keys()].sort((a, b) => a - b);
    for (const start of keys) {
        const need = counts.get(start);
        if (!need) continue;
        for (let k = 0; k < groupSize; k++) {
            const c = counts.get(start + k) || 0;
            if (c < need) return false;
            counts.set(start + k, c - need);
        }
    }
    return true;
};
