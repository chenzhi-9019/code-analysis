import java.util.HashMap;
import java.util.Map;

final class Traffic {
    private final int[] credit;
    private final Map<Character,String> receipts;

    Traffic(String ports, char spare) {
        credit = (ports + spare).chars().map(Traffic::parse).toArray();
        receipts = new HashMap<>();
    }

    Traffic(Traffic other) {
        credit = other.credit.clone();
        receipts = new HashMap<>(other.receipts);
    }

    static int parse(int c) {
        if (c == 'X') return -1;
        if (c == 'F') return 10;
        return c - '0';
    }

    void reset() {
        receipts.clear();
    }

    void replace(char lane, char value) {
        credit[lane == 'B' ? 10 : lane - '0'] = parse(value);
    }

    char route(Character client, String request) {
        String old = receipts.get(client);
        if (old != null) return request.equals(old) ? 'D' : 'C';
        int lane = request.charAt(0) - '0';
        int amount = request.charAt(1) - '0' + 1;
        int chosen = credit[lane] >= amount ? lane : 10;
        if (credit[chosen] < amount) {
            return credit[lane] < 0 && credit[10] < 0 ? 'U' : 'Q';
        }
        if (client != null) {
            credit[chosen] -= amount;
            receipts.put(client, request);
        }
        return chosen == lane ? 'P' : 'B';
    }
}
