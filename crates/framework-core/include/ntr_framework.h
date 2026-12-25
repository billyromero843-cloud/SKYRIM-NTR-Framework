#pragma once
#include <cstdint>
#include <cstddef>

#ifdef __cplusplus
extern "C" {
#endif
typedef struct NtrHandle NtrHandle;
NtrHandle* ntr_create_v1(void);
void ntr_destroy_v1(NtrHandle*);
void ntr_string_free_v1(char*);
// Called synchronously inside SKSE load; neither callback nor context is retained.
typedef uint32_t (*NtrResolveFn)(void* context, uint32_t old_id);
int32_t ntr_remap_v2(NtrHandle*, void* context, NtrResolveFn resolve);
int32_t ntr_bridge_v1(NtrHandle*, uint32_t command, const uint8_t* input, size_t length, char** output);
typedef uint32_t (*NtrSpawnFn)(uint32_t kind, const char* plugin, uint32_t form_id, const char* name, uint32_t old_ref);
int32_t ntr_probe_configure_v1(NtrHandle*, const uint8_t* package_root, size_t length, NtrSpawnFn spawn);
typedef uint32_t (*NtrSceneNativeFn)(uint32_t cmd, uint32_t a, uint32_t b, const char* text, const char* detail);
int32_t ntr_scene_configure_v1(NtrHandle*, const char* package_root, NtrSceneNativeFn callback);
void ntr_scene_actor_snapshot_v1(NtrHandle*, const uint8_t* input, size_t length);
void ntr_scene_tick_v2(NtrHandle*, uint32_t cell_id, uint32_t location_id, uint32_t interior, double elapsed_game_hours);
void ntr_scene_tick_v1(NtrHandle*, uint32_t cell_id, uint32_t location_id, double elapsed_game_hours);
#ifdef __cplusplus
}
#endif
