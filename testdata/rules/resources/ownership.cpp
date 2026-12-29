void mismatch() {
    int *data = new int[8];
    delete data;
}

void balanced() {
    int *values = new int[3];
    delete[] values;
}
