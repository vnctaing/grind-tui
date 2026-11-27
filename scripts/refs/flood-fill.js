var floodFill = function(image, sr, sc, color) {
    const original = image[sr][sc];
    if (original === color) return image;
    const stack = [[sr, sc]];
    while (stack.length > 0) {
        const [r, c] = stack.pop();
        if (r < 0 || r >= image.length || c < 0 || c >= image[r].length) continue;
        if (image[r][c] !== original) continue;
        image[r][c] = color;
        stack.push([r + 1, c], [r - 1, c], [r, c + 1], [r, c - 1]);
    }
    return image;
};
