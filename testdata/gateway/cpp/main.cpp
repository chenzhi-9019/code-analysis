#include "router.hpp"
#include <iostream>
#include <sstream>
#include <string>

int main() {
    std::string line;
    while (std::getline(std::cin, line)) {
        std::istringstream row(line);
        char standby;
        std::string config, op;
        if (!(row >> standby >> config)) return 2;
        Session session(config, standby);
        while (row >> op) std::cout << session.dispatch(op);
        std::cout << '\n';
    }
}
