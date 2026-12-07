var reverseKGroup = function(head, k) {
    const dummy = new ListNode(0, head);
    let prev = dummy;
    while (true) {
        let kth = prev;
        for (let i = 0; i < k && kth; i++) kth = kth.next;
        if (!kth) break;
        const next = kth.next;
        let first = prev.next;
        let last = first;
        let cur = first;
        let before = next;
        while (cur !== next) {
            const following = cur.next;
            cur.next = before;
            before = cur;
            cur = following;
        }
        prev.next = kth;
        prev = last;
    }
    return dummy.next;
};
