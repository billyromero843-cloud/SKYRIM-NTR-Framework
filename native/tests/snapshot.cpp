#include "../src/snapshot.h"
#include <cassert>
#include <iostream>

int main() {
    using namespace Snapshot;
    Streams streams{"{}", "{}", std::string(block * 5 - 1, 'a') + "\xe4\xb8\xad"};
    Reader good, missing, duplicate, wrong, truncated, corrupt;
    bool gap = false, repeated = false, mixed = false;
    unsigned n = 0;
    assert(write(streams, 42, [&](auto type, const void* bytes, auto size) {
        ++n;
        if (type != commitType) {
            assert(corrupt.add(type,bytes,size));
            if (n == 1) corrupt.data[0][0] ^= 1;
        } else assert(!corrupt.add(type,bytes,size));
        if (n != 4 && !missing.add(type, bytes, size)) gap = true;
        if (n == 1) {
            assert(duplicate.add(type, bytes, size));
            repeated = !duplicate.add(type, bytes, size);
            assert(wrong.add(type, bytes, size));
        }
        if (n == 2) {
            wrong.generation = 7;
            mixed = !wrong.add(type, bytes, size);
        }
        if (type != commitType) assert(truncated.add(type, bytes, size));
        return good.add(type, bytes, size);
    }));
    assert(gap && repeated && mixed && !missing.complete && !truncated.complete);
    assert(good.complete && good.data == streams);
    assert(!write(streams, 7, [](auto, const void*, auto) { return false; }));
    streams[1].resize(limits[1] + 1);
    assert(!write(streams, 7, [](auto, const void*, auto) { assert(false); return true; }));
    std::cout << "snapshot roundtrip, UTF-8 split, incomplete, duplicate, mixed, overflow and failed writes: OK\n";
}
