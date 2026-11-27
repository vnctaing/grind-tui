var MyQueue = function() {
    this.input = [];
    this.output = [];
};

MyQueue.prototype.push = function(x) {
    this.input.push(x);
};

MyQueue.prototype.pop = function() {
    this.refill();
    return this.output.pop();
};

MyQueue.prototype.peek = function() {
    this.refill();
    return this.output[this.output.length - 1];
};

MyQueue.prototype.empty = function() {
    return this.input.length === 0 && this.output.length === 0;
};

MyQueue.prototype.refill = function() {
    if (this.output.length === 0) {
        while (this.input.length > 0) {
            this.output.push(this.input.pop());
        }
    }
};
