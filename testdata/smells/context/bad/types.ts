class Device {
    lastReportFile?: string;
    prepareReport(file: string) { this.lastReportFile = file; }
    print() { return this.lastReportFile!.toUpperCase(); }
}

class Balance {
    constructor(public cents: number) {}
}

function withdraw(account: Balance, amount: number) {
    if (amount > 0 && account.cents >= amount) account.cents -= amount;
}

class MutableList {
    add(value: string) { return value; }
}
class LockedList extends MutableList {
    override add(value: string): never { throw Error(value); }
}

class Postal { dispatch(message: string) { return message; } }
class Email { submit(payload: string) { return payload; } }

interface Remote {
    query(): number;
    flashFirmware(bytes: number[]): void;
    restart(): void;
}
class ReadOnlySensor implements Remote {
    query() { return 25; }
    flashFirmware() { throw Error("unsupported"); }
    restart() { throw Error("unsupported"); }
}

class Category { constructor(public value: string) {} }

type Shape = { kind: "square" | "circle"; size: number };
function area(s: Shape) {
    switch (s.kind) {
        case "square": return s.size ** 2;
        case "circle": return Math.PI * s.size ** 2;
    }
}
function border(s: Shape) {
    switch (s.kind) {
        case "square": return 4 * s.size;
        case "circle": return 2 * Math.PI * s.size;
    }
}

class Printer<T> { constructor(public device: T) {} }
class Inkjet {}
class Laser {}
class InkjetPrinter extends Printer<Inkjet> {}
class LaserPrinter extends Printer<Laser> {}

class QueueBase { id = 0; }
class Numbered extends QueueBase {}
class Routed extends Numbered {}
class Tagged extends Routed {}
class JobQueue extends Tagged {}
