var multiply = function(num1, num2) {
    const digits = new Array(num1.length + num2.length).fill(0);
    for (let i = num1.length - 1; i >= 0; i--) {
        for (let j = num2.length - 1; j >= 0; j--) {
            const sum = (num1.charCodeAt(i) - 48) * (num2.charCodeAt(j) - 48) + digits[i + j + 1];
            digits[i + j + 1] = sum % 10;
            digits[i + j] += Math.floor(sum / 10);
        }
    }
    let start = 0;
    while (start < digits.length - 1 && digits[start] === 0) start++;
    return digits.slice(start).join('');
};
