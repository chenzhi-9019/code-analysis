static int read_value(int port) {
    return port < 0 ? 0 : port;
}

static int invoke_provider(int port) {
    return read_value(port);
}

static int provider_facade(int port) {
    return invoke_provider(port);
}

static int provider_proxy(int port) {
    return provider_facade(port);
}

int main(void) {
    return provider_proxy(4);
}
