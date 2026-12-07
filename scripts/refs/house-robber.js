var rob = function(nums) {
    let take = 0;
    let skip = 0;
    for (const n of nums) {
        const next = skip + n;
        skip = Math.max(skip, take);
        take = next;
    }
    return Math.max(take, skip);
};
