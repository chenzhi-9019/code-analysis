#include "router.hpp"

char Ledger::admit(int lane, int cost, char key) {
    const int code = lane * 10 + cost - 1;
    auto previous = receipts.find(key);
    if (previous != receipts.end())
        return previous->second == code ? 'D' : 'C';
    const auto choice = capacity[lane] >= cost ? lane : 10;
    if (capacity[choice] < cost)
        return capacity[lane] == -1 && capacity.back() == -1 ? 'U' : 'Q';
    if (key) {
        receipts.emplace(key, code);
        capacity[choice] -= cost;
    }
    return choice == lane ? 'P' : 'B';
}
