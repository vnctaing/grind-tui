var carFleet = function(target, position, speed) {
    const order = position.map((_, i) => i).sort((a, b) => position[b] - position[a]);
    let fleets = 0;
    let leadTime = -1;
    for (const i of order) {
        const time = (target - position[i]) / speed[i];
        if (time > leadTime) {
            fleets++;
            leadTime = time;
        }
    }
    return fleets;
};
