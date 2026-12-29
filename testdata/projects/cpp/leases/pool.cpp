#include "pool.hpp"

Pool::Lease::~Lease() {
    if (owner) owner->busy = false;
}

std::optional<Pool::Lease> Pool::take() {
    if (busy) return std::nullopt;
    busy = true;
    return Lease(*this);
}
