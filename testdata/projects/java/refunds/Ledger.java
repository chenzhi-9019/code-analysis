import java.util.HashMap;
import java.util.Map;

final class Ledger {
    private final Map<String, Long> accepted = new HashMap<>();
    private long remaining;

    Ledger(long cents) {
        if (cents < 0) throw new IllegalArgumentException();
        remaining = cents;
    }

    synchronized boolean refund(String id, long cents) {
        if (id == null || id.isBlank() || cents <= 0) return false;
        Long previous = accepted.get(id);
        if (previous != null) return previous == cents;
        if (cents > remaining) return false;
        accepted.put(id, cents);
        remaining -= cents;
        return true;
    }

    synchronized long balance() {
        return remaining;
    }
}
