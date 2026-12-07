var Twitter = function() {
    this.clock = 0;
    this.tweets = new Map();
    this.follows = new Map();
};

Twitter.prototype.postTweet = function(userId, tweetId) {
    if (!this.tweets.has(userId)) this.tweets.set(userId, []);
    this.tweets.get(userId).push([this.clock++, tweetId]);
};

Twitter.prototype.getNewsFeed = function(userId) {
    const sources = new Set([userId, ...(this.follows.get(userId) || [])]);
    const candidates = [];
    for (const source of sources) {
        const list = this.tweets.get(source) || [];
        for (let i = list.length - 1, taken = 0; i >= 0 && taken < 10; i--, taken++) {
            candidates.push(list[i]);
        }
    }
    candidates.sort((a, b) => b[0] - a[0]);
    return candidates.slice(0, 10).map((t) => t[1]);
};

Twitter.prototype.follow = function(followerId, followeeId) {
    if (!this.follows.has(followerId)) this.follows.set(followerId, new Set());
    this.follows.get(followerId).add(followeeId);
};

Twitter.prototype.unfollow = function(followerId, followeeId) {
    if (this.follows.has(followerId)) this.follows.get(followerId).delete(followeeId);
};
