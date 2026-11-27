var MedianFinder = function() {
    this.nums = [];
};

MedianFinder.prototype.addNum = function(num) {
    let lo = 0;
    let hi = this.nums.length;
    while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (this.nums[mid] < num) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    this.nums.splice(lo, 0, num);
};

MedianFinder.prototype.findMedian = function() {
    const n = this.nums.length;
    const mid = n >> 1;
    if (n % 2 === 1) {
        return this.nums[mid];
    }
    return (this.nums[mid - 1] + this.nums[mid]) / 2;
};
