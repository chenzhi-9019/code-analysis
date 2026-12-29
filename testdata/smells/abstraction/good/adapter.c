static int read_value(int port) {
    return port < 0 ? 0 : port;
}

int main(void) {
    return read_value(4);
}
