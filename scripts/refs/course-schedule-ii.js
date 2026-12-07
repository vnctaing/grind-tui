var findOrder = function(numCourses, prerequisites) {
    const next = Array.from({ length: numCourses }, () => []);
    const pending = new Array(numCourses).fill(0);
    for (const [course, prereq] of prerequisites) {
        next[prereq].push(course);
        pending[course]++;
    }
    const ready = [];
    for (let i = 0; i < numCourses; i++) {
        if (pending[i] === 0) ready.push(i);
    }
    const order = [];
    while (ready.length > 0) {
        const course = ready.pop();
        order.push(course);
        for (const after of next[course]) {
            pending[after]--;
            if (pending[after] === 0) ready.push(after);
        }
    }
    return order.length === numCourses ? order : [];
};
