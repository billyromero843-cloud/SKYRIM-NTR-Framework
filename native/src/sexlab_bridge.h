#pragma once

#include <cstdint>
#include <string_view>

struct NtrHandle;

namespace SexLabBridge {
// Register once during SKSE Load. The remaining public functions are game-thread only.
bool Register();
bool Available();
bool ControlsActor(std::uint32_t form_id);
bool CanDelete(std::uint32_t form_id);
bool Request(std::string_view operation, std::string_view scene, std::string_view actors);
bool Stop(std::string_view operation);
void Reset();
void Tick(NtrHandle* handle);
}
