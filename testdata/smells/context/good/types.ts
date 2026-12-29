class Device {
    print(file: string) { return file.toUpperCase(); }
}

class Balance {
    constructor(private cents: number) {}
    withdraw(amount: number) {
        if (amount > 0 && this.cents >= amount) this.cents -= amount;
    }
}

interface Readable { list(): readonly string[]; }
interface Writable extends Readable { add(value: string): void; }
class LockedList implements Readable {
    list() { return []; }
}

interface Delivery { send(message: string): string; }
class Postal implements Delivery { send(message: string) { return message; } }
class Email implements Delivery { send(message: string) { return message; } }

interface Query { query(): number; }
interface Maintenance { flashFirmware(bytes: number[]): void; restart(): void; }
class ReadOnlySensor implements Query {
    query() { return 25; }
}

type Category = string;

interface Shape { area(): number; border(): number; }
class Square implements Shape {
    constructor(private size: number) {}
    area() { return this.size ** 2; }
    border() { return 4 * this.size; }
}
class Circle implements Shape {
    constructor(private radius: number) {}
    area() { return Math.PI * this.radius ** 2; }
    border() { return 2 * Math.PI * this.radius; }
}

class Printer<T> { constructor(public device: T) {} }
class Inkjet {}
class Laser {}
const laserPrinter = new Printer(new Laser());

class JobQueue { id = 0; }
