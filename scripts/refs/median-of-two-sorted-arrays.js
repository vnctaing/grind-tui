var findMedianSortedArrays = function(nums1, nums2) {
    if (nums1.length > nums2.length) return findMedianSortedArrays(nums2, nums1);
    const m = nums1.length;
    const n = nums2.length;
    const half = (m + n + 1) >> 1;
    let lo = 0;
    let hi = m;
    while (lo <= hi) {
        const i = (lo + hi) >> 1;
        const j = half - i;
        const left1 = i === 0 ? -Infinity : nums1[i - 1];
        const right1 = i === m ? Infinity : nums1[i];
        const left2 = j === 0 ? -Infinity : nums2[j - 1];
        const right2 = j === n ? Infinity : nums2[j];
        if (left1 > right2) {
            hi = i - 1;
        } else if (left2 > right1) {
            lo = i + 1;
        } else {
            const maxLeft = Math.max(left1, left2);
            if ((m + n) % 2 === 1) return maxLeft;
            return (maxLeft + Math.min(right1, right2)) / 2;
        }
    }
};
