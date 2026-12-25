#pragma once

#include <cstdint>
#include <string_view>

struct NtrHandle;

namespace TravelBridge {
// Register once during SKSE Load. The remaining functions are game-thread only.
bool Register();
bool Available();
bool Request(std::uint32_t actor, std::uint32_t target, std::string_view operation, std::string_view options);
bool Stop(std::string_view operation);
bool ControlsActor(std::uint32_t actor);
void Tick(NtrHandle* handle, bool playing);
void Reset();
}
