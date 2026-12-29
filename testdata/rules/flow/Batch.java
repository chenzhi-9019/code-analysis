final class Batch {
    int save(int id, int status, int owner, int time, int code, int channel, int flags) {
        return status == 0 ? id : -code;
    }

    int count(int[] records) {
        int valid = 0;
        for (int value : records) {
            if (value > 0) valid++;
        }
        return valid;
    }
}
