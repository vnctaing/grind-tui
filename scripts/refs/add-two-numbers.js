var addTwoNumbers = function(l1, l2) {
    const digits = [];
    let carry = 0;
    while (l1 || l2 || carry) {
        const sum = (l1 ? l1.val : 0) + (l2 ? l2.val : 0) + carry;
        digits.push(sum % 10);
        carry = Math.floor(sum / 10);
        l1 = l1 ? l1.next : null;
        l2 = l2 ? l2.next : null;
    }
    let head = null;
    for (let i = digits.length - 1; i >= 0; i--) head = new ListNode(digits[i], head);
    return head;
};
