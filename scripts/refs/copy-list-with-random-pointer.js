var copyRandomList = function(head) {
    const copies = new Map();
    for (let n = head; n; n = n.next) copies.set(n, new _Node(n.val, null, null));
    for (let n = head; n; n = n.next) {
        const copy = copies.get(n);
        copy.next = n.next ? copies.get(n.next) : null;
        copy.random = n.random ? copies.get(n.random) : null;
    }
    return head ? copies.get(head) : null;
};
