/**
 * @param {string} digits
 * @return {string[]}
 */
var letterCombinations = function(digits) {
    const letters = {
        2: 'abc', 3: 'def', 4: 'ghi', 5: 'jkl',
        6: 'mno', 7: 'pqrs', 8: 'tuv', 9: 'wxyz',
    };
    let combos = [''];
    for (const digit of digits) {
        const next = [];
        for (const prefix of combos) {
            for (const letter of letters[digit]) {
                next.push(prefix + letter);
            }
        }
        combos = next;
    }
    return combos;
};
