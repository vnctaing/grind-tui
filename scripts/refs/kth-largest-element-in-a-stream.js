
var KthLargest = function(k, nums) {
    this.k = k;
    this.sorted = [];
    for (const value of nums) this.insert(value);
};

KthLargest.prototype.insert = function(value) {
    let lo = 0;
    let hi = this.sorted.length;
    while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (this.sorted[mid] < value) lo = mid + 1;
        else hi = mid;
    }
    this.sorted.splice(lo, 0, value);
};

KthLargest.prototype.add = function(val) {
    this.insert(val);
    return this.sorted[this.sorted.length - this.k];
};
