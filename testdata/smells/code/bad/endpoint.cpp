#include <string>
std::string address(std::string host, int port, bool tls) {
    return (tls ? "tls:" : "tcp:") + host + ":" + std::to_string(port);
}
bool valid(std::string host, int port, bool tls) {
    return !host.empty() && port > 0 && (!tls || port != 80);
}
int timeout(std::string host, int port, bool tls) {
    return host == "local" ? 1 : (tls && port == 443 ? 5 : 3);
}
