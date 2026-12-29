#include <string>
struct Endpoint { std::string host; int port; bool tls; };
std::string address(const Endpoint& e) {
    return (e.tls ? "tls:" : "tcp:") + e.host + ":" + std::to_string(e.port);
}
bool valid(const Endpoint& e) {
    return !e.host.empty() && e.port > 0 && (!e.tls || e.port != 80);
}
int timeout(const Endpoint& e) {
    return e.host == "local" ? 1 : (e.tls && e.port == 443 ? 5 : 3);
}
