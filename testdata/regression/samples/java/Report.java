public class Report {
    static long renderDaily(long[] samples, long cap) {
        long acc = 0;
        for (long sample : samples) {
            acc += sample > cap ? cap : sample;
        }
        return acc;
    }

    static long renderWeekly(long[] values, long ceiling) {
        long total = 0;
        for (long value : values) {
            total += value > ceiling ? ceiling : value;
        }
        return total;
    }
}
