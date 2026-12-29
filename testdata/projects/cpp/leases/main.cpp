#include "pool.hpp"
#include <cassert>
#include <stdexcept>
#include <type_traits>

static void dispatch(Pool& pool) {
    auto handle = pool.take();
    assert(handle);
    auto moved = std::move(*handle);
    handle.reset();
    assert(!pool.take());
    throw std::runtime_error("cancelled");
}

int main() {
    static_assert(!std::is_copy_constructible_v<Pool::Lease>);
    Pool pool;
    try {
        dispatch(pool);
        return 1;
    } catch (const std::runtime_error&) {
        auto retry = pool.take();
        assert(retry);
        assert(!pool.take());
    }
    assert(pool.take());
}
