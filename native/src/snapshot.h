#pragma once
#include <array>
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <string>
#include <vector>

// A snapshot consists of three ordered byte streams followed by a commit record.
// Split bytes, not JSON strings: a chunk boundary may bisect a UTF-8 character.
namespace Snapshot {
constexpr std::uint32_t chunkType = 0x3243544E;
constexpr std::uint32_t commitType = 0x324D544E;
constexpr std::uint32_t version = 2;
constexpr std::uint32_t block = 1024 * 1024;
constexpr std::array<std::size_t, 3> limits{65536, 65536, 64 * 1024 * 1024};
using Streams = std::array<std::string, 3>;
struct Header {
    std::uint64_t generation;
    std::uint32_t stream;
    std::uint32_t offset;
};
static_assert(sizeof(Header) == 16);
struct Commit {
    std::uint64_t generation;
    std::array<std::uint32_t, 3> sizes;
    std::uint32_t chunks;
    std::array<std::uint32_t,3> checksums;
    std::uint32_t reserved;
};
static_assert(sizeof(Commit) == 40);

inline std::uint32_t checksum(const std::string& data) {
    std::uint32_t value = 2166136261u;
    for (unsigned char byte : data) value = (value ^ byte) * 16777619u;
    return value;
}

template<class Writer>
bool write(const Streams& data, std::uint64_t generation, Writer send) {
    Commit end{generation, {}, 0, {}, 0};
    for (std::size_t i = 0; i < data.size(); ++i) {
        if (data[i].empty() || data[i].size() > limits[i]) return false;
        end.sizes[i] = static_cast<std::uint32_t>(data[i].size());
        end.checksums[i] = checksum(data[i]);
    }
    std::vector<char> bytes(block + sizeof(Header));
    for (std::uint32_t i = 0; i < data.size(); ++i) {
        for (std::uint32_t start = 0; start < end.sizes[i]; start += block) {
            const auto length = std::min(block, end.sizes[i] - start);
            const Header header{generation, i, start};
            std::memcpy(bytes.data(), &header, sizeof(header));
            std::memcpy(bytes.data() + sizeof(header), data[i].data() + start, length);
            if (!send(chunkType, bytes.data(), static_cast<std::uint32_t>(sizeof(Header)) + length)) return false;
            ++end.chunks;
        }
    }
    return send(commitType, &end, sizeof(end));
}

struct Reader {
    Streams data;
    std::uint64_t generation{};
    std::uint32_t chunks{};
    bool complete{};
    bool add(std::uint32_t type, const void* bytes, std::size_t size) {
        if (complete) return false;
        if (type == commitType) {
            if (size != sizeof(Commit)) return false;
            Commit end{};
            std::memcpy(&end, bytes, size);
            if (end.generation != generation || end.chunks != chunks) return false;
            for (std::size_t i = 0; i < data.size(); ++i)
                if (data[i].empty() || data[i].size() != end.sizes[i] ||
                    end.reserved || checksum(data[i]) != end.checksums[i]) return false;
            complete = true;
            return true;
        }
        if (type != chunkType || size <= sizeof(Header) || size > block + sizeof(Header)) return false;
        Header h{};
        std::memcpy(&h, bytes, sizeof(h));
        if (chunks == 0) generation = h.generation;
        if (generation != h.generation || h.stream >= data.size()) return false;
        auto& dest = data[h.stream];
        const auto length = size - sizeof(h);
        if (dest.size() != h.offset || dest.size() + length > limits[h.stream]) return false;
        dest.append(static_cast<const char*>(bytes) + sizeof(h), length);
        ++chunks;
        return true;
    }
};
}
