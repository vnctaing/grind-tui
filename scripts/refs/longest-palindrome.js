var longestPalindrome = function(s) {
    const counts = new Map();
    for (const letter of s) {
        counts.set(letter, (counts.get(letter) || 0) + 1);
    }
    let length = 0;
    let hasOdd = false;
    for (const count of counts.values()) {
        length += count - (count % 2);
        if (count % 2 === 1) hasOdd = true;
    }
    return hasOdd ? length + 1 : length;
};
