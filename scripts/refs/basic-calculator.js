var calculate = function(s) {
    const stack = [];
    let result = 0;
    let number = 0;
    let sign = 1;
    for (const ch of s) {
        if (ch >= '0' && ch <= '9') {
            number = number * 10 + (ch.charCodeAt(0) - 48);
        } else if (ch === '+' || ch === '-') {
            result += sign * number;
            number = 0;
            sign = ch === '+' ? 1 : -1;
        } else if (ch === '(') {
            stack.push(result, sign);
            result = 0;
            sign = 1;
        } else if (ch === ')') {
            result += sign * number;
            number = 0;
            const outerSign = stack.pop();
            const outerResult = stack.pop();
            result = outerResult + outerSign * result;
            sign = 1;
        }
    }
    return result + sign * number;
};
