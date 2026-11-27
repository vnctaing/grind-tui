var TimeMap = function() {
    this.store = new Map();
};

TimeMap.prototype.set = function(key, value, timestamp) {
    if (!this.store.has(key)) {
        this.store.set(key, []);
    }
    this.store.get(key).push([timestamp, value]);
};

TimeMap.prototype.get = function(key, timestamp) {
    const entries = this.store.get(key);
    if (entries === undefined) {
        return "";
    }
    let lo = 0;
    let hi = entries.length;
    while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (entries[mid][0] <= timestamp) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    return lo === 0 ? "" : entries[lo - 1][1];
};
