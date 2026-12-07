var DetectSquares = function() {
    this.counts = new Map();
    this.points = [];
};

const pointKey = (x, y) => x + ',' + y;

/**
 * @param {number[]} point
 * @return {void}
 */
DetectSquares.prototype.add = function(point) {
    const [x, y] = point;
    const key = pointKey(x, y);
    this.counts.set(key, (this.counts.get(key) || 0) + 1);
    this.points.push([x, y]);
};

/**
 * @param {number[]} point
 * @return {number}
 */
DetectSquares.prototype.count = function(point) {
    const [x, y] = point;
    let total = 0;
    for (const [px, py] of this.points) {
        const dx = Math.abs(px - x);
        if (dx === 0 || dx !== Math.abs(py - y)) continue;
        const corner1 = this.counts.get(pointKey(px, y)) || 0;
        const corner2 = this.counts.get(pointKey(x, py)) || 0;
        total += corner1 * corner2;
    }
    return total;
};
