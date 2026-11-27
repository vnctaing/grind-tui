var largestRectangleArea = function(heights) {
    const stack = [];
    let best = 0;
    for (let i = 0; i <= heights.length; i++) {
        const h = i === heights.length ? 0 : heights[i];
        while (stack.length && heights[stack[stack.length - 1]] >= h) {
            const height = heights[stack.pop()];
            const left = stack.length ? stack[stack.length - 1] + 1 : 0;
            best = Math.max(best, height * (i - left));
        }
        stack.push(i);
    }
    return best;
};
