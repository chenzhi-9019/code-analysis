#pragma once
#include <optional>
#include <utility>

class Pool {
    bool busy = false;
public:
    class Lease {
        Pool* owner;
    public:
        explicit Lease(Pool& p): owner(&p) {}
        Lease(const Lease&) = delete;
        Lease(Lease&& other) noexcept: owner(std::exchange(other.owner, nullptr)) {}
        ~Lease();
    };
    std::optional<Lease> take();
};
