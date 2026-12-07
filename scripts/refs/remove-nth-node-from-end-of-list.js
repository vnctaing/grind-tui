var removeNthFromEnd = function(head, n) {
    const dummy = { val: 0, next: head };
    let fast = dummy;
    let slow = dummy;
    for (let i = 0; i <= n; i++) fast = fast.next;
    while (fast !== null) {
        fast = fast.next;
        slow = slow.next;
    }
    slow.next = slow.next.next;
    return dummy.next;
};
