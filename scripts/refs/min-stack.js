var MinStack = function() {
    this.stack = [];
    this.mins = [];
};

MinStack.prototype.push = function(value) {
    this.stack.push(value);
    const min = this.mins.length ? this.mins[this.mins.length - 1] : value;
    this.mins.push(Math.min(min, value));
};

MinStack.prototype.pop = function() {
    this.stack.pop();
    this.mins.pop();
};

MinStack.prototype.top = function() {
    return this.stack[this.stack.length - 1];
};

MinStack.prototype.getMin = function() {
    return this.mins[this.mins.length - 1];
};
