interface PricePolicy { int apply(int amount); }
final class OnlyPolicy implements PricePolicy {
    public int apply(int amount) { return amount; }
}
final class PolicyFactory {
    PricePolicy create() { return new OnlyPolicy(); }
}
final class PolicyFactoryProvider {
    PolicyFactory factory() { return new PolicyFactory(); }
}

final class CounterBuilder {
    private int start;
    CounterBuilder startAt(int seed) { start = seed; return this; }
    Counter build() { return new Counter(start); }
}
record Counter(int seed) {}

abstract class RecordBase<T, ID, CACHE, MAPPER, SESSION> {
    abstract T load(ID key);
}

final class FutureOptions {
    boolean enableSharding;
    boolean multiCloud;
    int unusedReplicaCount;
}

final class EventBus {
    Runnable listener;
    void send() { listener.run(); }
}
final class Button {
    final EventBus bus;
    Button(EventBus bus) { this.bus = bus; }
    void press() { bus.send(); }
}

final class Registry {
    static final java.util.Map<String,Object> instances = new java.util.HashMap<>();
}
final class Worker {
    void execute() { ((Runnable) Registry.instances.get("task")).run(); }
}

final class ClockHolder {
    static ClockHolder instance = new ClockHolder();
    long now() { return System.nanoTime(); }
}

abstract class Mapper {
    abstract String before(String s);
    abstract String after(String s);
    String render(String s) { return after(before(s)); }
}
final class PlainMapper extends Mapper {
    String before(String s) { return s; }
    String after(String s) { return s; }
}
