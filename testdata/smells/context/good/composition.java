final class Price {
    int charge(int amount) { return amount; }
}
record Counter(int seed) {}

interface RecordStore<T, ID> {
    T load(ID key);
}

record Options(int timeoutSeconds) {}

final class Button {
    private final Runnable onPress;
    Button(Runnable onPress) { this.onPress = onPress; }
    void press() { onPress.run(); }
}

final class Worker {
    private final Runnable task;
    Worker(Runnable task) { this.task = task; }
    void execute() { task.run(); }
}

record Timer(java.util.function.LongSupplier clock) {
    long now() { return clock.getAsLong(); }
}

final class PlainMapper {
    String render(String s) { return s; }
}
