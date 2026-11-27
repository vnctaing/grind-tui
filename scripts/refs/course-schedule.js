var canFinish = function(numCourses, prerequisites) {
    const indegree = new Array(numCourses).fill(0);
    const unlocks = Array.from({ length: numCourses }, () => []);
    for (const [course, prereq] of prerequisites) {
        indegree[course]++;
        unlocks[prereq].push(course);
    }
    const ready = [];
    for (let course = 0; course < numCourses; course++) {
        if (indegree[course] === 0) ready.push(course);
    }
    let finished = 0;
    while (ready.length > 0) {
        const course = ready.pop();
        finished++;
        for (const next of unlocks[course]) {
            indegree[next]--;
            if (indegree[next] === 0) ready.push(next);
        }
    }
    return finished === numCourses;
};
