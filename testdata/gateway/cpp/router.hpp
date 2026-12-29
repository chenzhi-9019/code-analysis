#pragma once
#include <array>
#include <map>
#include <optional>
#include <string_view>

struct Ledger {
    std::array<int, 11> capacity{};
    std::map<char, int> receipts;
    char admit(int lane, int cost, char key);
};

class Session {
    Ledger current;
    std::optional<Ledger> checkpoint;
    char control(char action);
public:
    Session(std::string_view lanes, char spare);
    char dispatch(std::string_view event);
};
