// Minimal offline SKSE host. No game functions, real saves or Papyrus VM.
#include <Windows.h>
#include <array>
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cwchar>

using U = std::uint32_t;
constexpr U se = 0x01050610, ae640 = 0x01062800, ae1170 = 0x01064920;
constexpr std::array accepted{se, ae640, ae1170};
struct Version {
    U format, revision;
    char name[256], author[256], email[252];
    U flagsEx, flags;
    std::array<U, 16> versions;
    U minSKSE;
};
static_assert(sizeof(Version) == 0x350);
struct Info { U version; const char* name; U revision; };
struct Host {
    U skse, runtime, editorVersion, editor;
    void* (*query)(U);
    U (*handle)();
    U (*release)();
    const void* (*info)(const char*);
};
static U record, listeners;
static std::array<void*, 3> callbacks{};
struct Serialization {
    U version = 4;
    void (*setID)(U, U) = [](U h, U id) { assert(h == 42); record = id; };
    void (*revert)(U, void*) = [](U, void* f) { callbacks[0] = f; };
    void (*save)(U, void*) = [](U, void* f) { callbacks[1] = f; };
    void (*load)(U, void*) = [](U, void* f) { callbacks[2] = f; };
};
struct Messaging {
    U version = 2;
    bool (*listen)(U, const char*, void*) = [](U h, const char* sender, void* cb) {
        ++listeners;
        return h == 42 && cb && std::strcmp(sender, "SKSE") == 0;
    };
    void* dispatch = nullptr;
    void* (*events)(U) = [](U) -> void* { return nullptr; };
};
static void* query(U id) {
    static Serialization serial;
    static Messaging messaging;
    static U taskVersion = 2;
    switch (id) {
    case 3: return &serial;
    case 4: return &taskVersion;
    case 5: return &messaging;
    default: return nullptr;
    }
}
int wmain(int argc, wchar_t** argv) {
    assert(argc == 4);
    const auto dll = LoadLibraryW(argv[1]);
    assert(dll);
    auto version = reinterpret_cast<const Version*>(GetProcAddress(dll, "SKSEPlugin_Version"));
    auto check = reinterpret_cast<bool (*)(const Host*, Info*)>(GetProcAddress(dll, "SKSEPlugin_Query"));
    auto load = reinterpret_cast<bool (*)(const Host*)>(GetProcAddress(dll, "SKSEPlugin_Load"));
    assert(version && check && load);
    assert(version->format == 1 && std::strcmp(version->name, "NTRFramework") == 0);
    assert(version->flagsEx == 0 && version->flags == 4);
    for (size_t i = 0; i < accepted.size(); ++i) assert(version->versions[i] == accepted[i]);
    assert(version->versions[accepted.size()] == 0);
    const U runtime = std::wcstoul(argv[2], nullptr, 16);
    Host host{static_cast<U>(std::wcstoul(argv[3], nullptr, 16)), runtime, 0, 0, query,
              [] { return 42u; }, [] { return 1u; }, nullptr};
    Info info{};
    assert(version->minSKSE <= host.skse);
    assert(!check(nullptr, &info) && !check(&host, nullptr) && !load(nullptr));
    host.editor = 1;
    assert(!check(&host, &info) && !load(&host));
    host.editor = 0;
    for (auto unsupported : {0u, 0x010400F0u, 0x01061610u, 0x010646A0u, 0x01064921u, 0x010649B1u, 0x01070680u}) {
        host.runtime = unsupported;
        assert(!check(&host, &info) && !load(&host));
    }
    host.runtime = runtime;
    assert(check(&host, &info));
    assert(info.version == 1 && info.revision == version->revision && !std::strcmp(info.name, version->name));
    assert(load(&host));
    assert(record == 0x4652544E && listeners == 1);
    for (auto callback : callbacks) assert(callback);
    std::printf("PASS runtime=%08X SKSE=%08X revision=%u; Query, Version, Load, messaging, serialization\n",
                runtime, host.skse, version->revision);
}
