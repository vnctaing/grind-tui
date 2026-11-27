var minWindow = function(s, t) {
    const need = new Map();
    for (const ch of t) need.set(ch, (need.get(ch) || 0) + 1);
    let missing = t.length;
    let best = '';
    let left = 0;
    for (let right = 0; right < s.length; right++) {
        const r = s[right];
        need.set(r, (need.get(r) || 0) - 1);
        if (need.get(r) >= 0) missing--;
        while (missing === 0) {
            if (best === '' || right - left + 1 < best.length) best = s.slice(left, right + 1);
            const l = s[left];
            need.set(l, need.get(l) + 1);
            if (need.get(l) > 0) missing++;
            left++;
        }
    }
    return best;
};
