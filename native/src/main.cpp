#include <RE/Skyrim.h>
#include <SKSE/SKSE.h>
#define NOMINMAX
#include <MagelightUI_API.h>
#include "ntr_framework.h"
#include "sexlab_bridge.h"
#include "travel_bridge.h"
#include "snapshot.h"
#include "diagnostics.h"
#include "wardrobe.h"
#include "entrance.h"
#include "../version.h"
#include <algorithm>
#include <limits>
#include <utility>
#include <chrono>
#include <charconv>
#include <thread>
#include <cmath>
#include <atomic>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <mutex>
#include <memory>
#include <string>
#include <string_view>
#include <optional>
#include <vector>
#include <deque>
#include <unordered_map>
#include <unordered_set>
#include "encounter.h"

namespace {
// AE reads the exported data before loading the DLL. Use an explicit list:
// SKSE ignores compatibleVersions when the version-independent flag is set.
constexpr auto plugin_info = [] {
    SKSE::PluginVersionData data{};
    data.PluginName("NTRFramework");
    data.AuthorName("NTR Framework");
    data.pluginVersion = 13;
    data.UsesStructsPost629();
    data.CompatibleVersions({ REL::Version{1, 5, 97, 0}, REL::Version{1, 6, 640, 0}, REL::Version{1, 6, 1170, 0} });
    return data;
}();

bool supported_runtime(const SKSE::QueryInterface* skse) {
    if (!skse || skse->IsEditor()) return false;
    const auto runtime = skse->RuntimeVersion().pack();
    for (auto version : plugin_info.compatibleVersions) {
        if (!version) break;
        if (runtime == version) return true;
    }
    return false;
}

using namespace MAGELIGHT_API;
const MagelightApi4* api{};
ModId mod{};
ViewId view{};
ViewId note_view{};
ViewId scene_view{};
ViewId dialogue_view{};
ViewId monitor_view{};
bool monitor_enabled{},monitor_visible{},monitor_zh{};
std::string trace_plugin;
uint32_t trace_local{};
std::filesystem::path journal;
enum class ChoiceMode { idle, requested, entered, canceling, closing };
ChoiceMode choice_mode{};
bool choice_dom_ready{};
bool choice_presented{};
bool dialogue_failed{};
bool choice_failed{};
bool settings_failed{};
using UiClock = std::chrono::steady_clock;
std::optional<UiClock::time_point> dialogue_until;
UiClock::time_point ui_load_deadline;
struct UiRequest {
    uint32_t command{};
    uint32_t actor{};
    uint32_t target{};
    std::string payload;
    std::string operation;
    std::chrono::milliseconds duration{};
    uint64_t epoch{};
    UiClock::time_point expires{};
};
// Accessed only on the game thread, including the Rust callback and Magelight events.
std::deque<UiRequest> ui_queue;
std::optional<UiRequest> active_ui;
constexpr size_t ui_queue_limit = 8;
constexpr auto ui_queue_ttl = std::chrono::seconds(120);
constexpr auto ui_load_timeout = std::chrono::seconds(8);
std::atomic_uint64_t dialogue_token{};
bool dialogue_dom_ready{};
std::atomic_bool tick_queued{};
std::optional<double> last_hours;
bool scene_ready{};
std::string current_note;
bool in_game{};
bool save_blocked{};
bool save_warning{};
std::unordered_set<uint32_t> reserved;
std::unordered_set<uint32_t> held_ai, directed_idle, drawn_weapon;
void release_direction(RE::Actor* actor,uint32_t id){
    const bool live=actor && !actor->IsDeleted() && !actor->IsDead() && !actor->IsDisabled();
    if(directed_idle.erase(id) && live && actor->Is3DLoaded())actor->NotifyAnimationGraph("IdleForceDefaultState");
    if(drawn_weapon.erase(id) && live && !actor->IsInCombat())actor->DrawWeaponMagicHands(false);
    if(held_ai.erase(id) && live)actor->EvaluatePackage(true,false);
}
std::unordered_set<uint32_t> directed_gaze;
// Save only the temporary changes we made, never live handles or operation tickets.
constexpr uint32_t direction_record=0x5244544E;
struct Direction {
    uint32_t actor,base,flags;
    enum : uint32_t { fight=1,essential=2,idle=4,draw=8,hold=16,gaze=32,confidence=64 };
};
std::vector<Direction> recovery;
bool save_direction(SKSE::SerializationInterface* serial){
    std::vector<Direction> entries;
    auto ids=reserved;
    for(auto& m:Encounter::battle.group)if(auto a=m.handle.get())ids.insert(a->GetFormID());
    for(auto id:ids){
        auto* a=RE::TESForm::LookupByID<RE::Actor>(id);
        if(!a||!a->GetBaseObject()||a->IsDeleted())continue;
        uint32_t flags=0;
        for(auto& m:Encounter::battle.group)if(m.handle.get().get()==a){
            flags|=Direction::fight;
            if(m.addedEssential)flags|=Direction::essential;
            if(m.addedConfidence)flags|=Direction::confidence;
        }
        if(directed_idle.contains(id))flags|=Direction::idle;
        if(drawn_weapon.contains(id))flags|=Direction::draw;
        if(held_ai.contains(id))flags|=Direction::hold;
        if(directed_gaze.contains(id))flags|=Direction::gaze;
        if(flags)entries.push_back({id,a->GetBaseObject()->GetFormID(),flags});
    }
    return entries.empty() || (entries.size()<=1024 &&
        serial->WriteRecord(direction_record,1,entries.data(),uint32_t(entries.size()*sizeof(Direction))));
}
void restore_direction(){
    for(auto [id,base,flags]:recovery){
        auto* a=RE::TESForm::LookupByID<RE::Actor>(id);
        if(!a||a->IsDeleted()||a->IsMarkedForDeletion()||!a->GetBaseObject()||a->GetBaseObject()->GetFormID()!=base)continue;
        if(flags&Direction::fight){
            const bool added=(flags&Direction::essential) && a!=RE::PlayerCharacter::GetSingleton()
                && a->GetActorBase() && !a->GetActorBase()->IsEssential();
            const bool adjusted=(flags&Direction::confidence) && Encounter::practiceActor(a);
            Encounter::battle.group.push_back({a->GetHandle(),added,adjusted});
        }
        if(a->IsDynamicForm()){
            if(flags&Direction::idle)directed_idle.insert(id);
            if(flags&Direction::draw)drawn_weapon.insert(id);
            if(flags&Direction::hold)held_ai.insert(id);
            release_direction(a,id);
        }
        if((flags&Direction::gaze)&&a->Is3DLoaded()){
            if(auto* process=a->GetActorRuntimeData().currentProcess)process->ClearActionHeadtrackTarget(false);
        }
    }
    recovery.clear();
    Encounter::clear();
}
UiClock::time_point next_scan{};
uint32_t previous_cell{};
NtrHandle* state{};
std::atomic_uint64_t generation{0};
// Callbacks may arrive off-thread or while the Rust handle is borrowed.
// Queue only copied data and dispatch on the next game-thread update.
struct QuestEvents final : RE::BSTEventSink<SKSE::ModCallbackEvent>,
                           RE::BSTEventSink<RE::TESSleepStopEvent>,
                           RE::BSTEventSink<RE::TESWaitStopEvent> {
    std::mutex guard;
    std::deque<std::string> pending;
    void push(std::string_view s) noexcept {
        if (s.empty() || s.size()>640) return;
        try {
            std::lock_guard lock(guard);
            if (pending.size()<64) pending.emplace_back(s);
        } catch (...) {}
    }
    using RC=RE::BSEventNotifyControl;
    RC ProcessEvent(const SKSE::ModCallbackEvent* e,RE::BSTEventSource<SKSE::ModCallbackEvent>*) override {
        if(e && std::string_view(e->eventName)=="NTRFramework_In" && std::string_view(e->strArg).contains('|'))
            push(std::string_view(e->strArg));
        return RC::kContinue;
    }
    RC ProcessEvent(const RE::TESSleepStopEvent* e,RE::BSTEventSource<RE::TESSleepStopEvent>*) override {
        if(e && !e->interrupted) push("sleep");
        return RC::kContinue;
    }
    RC ProcessEvent(const RE::TESWaitStopEvent* e,RE::BSTEventSource<RE::TESWaitStopEvent>*) override {
        if(e && !e->interrupted) push("wait");
        return RC::kContinue;
    }
    void drain(){
        std::deque<std::string> batch;
        { std::lock_guard lock(guard);batch.swap(pending); }
        for(const auto& line:batch){
            char* raw{};
            ntr_bridge_v1(state,18,reinterpret_cast<const uint8_t*>(line.data()),line.size(),&raw);
            ntr_string_free_v1(raw);
        }
    }
} quest_events;
constexpr auto record = 0x4652544Eu;
constexpr auto resource_record = 0x4353524Eu;
constexpr auto scene_record = 0x5347524Eu;
constexpr auto limit = 65536u;
constexpr auto channel = "ntrFrameworkSettingsState";
void log(const char* line) noexcept {
    if(!Diag::level.load())return;
    const std::string_view s(line);
    const bool error=!s.contains("message box dismissed") &&
        (s.contains("fail")||s.contains("Fail")||s.contains("error=")||s.contains("rejected")||
         s.contains("unavailable")||s.contains("could not")||s.contains("exception")||s.contains("expired")||
         s.contains("isolated")||s.contains("queue full")||s.contains("suspended")||s.contains("refusing"));
    if(Diag::level.load()>=(error?1u:2u))OutputDebugStringA(line);
    Diag::write(error?1:2,s.starts_with("[scene]")?"scene":"host",s);
}

using RustString = std::unique_ptr<char, decltype(&ntr_string_free_v1)>;

uint32_t spawn_probe(uint32_t kind, const char* plugin, uint32_t form_id, const char* name, uint32_t old_ref) noexcept {
    try {
        const auto fail = [kind, form_id, old_ref](const char* reason) -> uint32_t {
            const auto message = std::format("resource probe failed: kind={} template={:08X} old={:08X} reason={}\n", kind, form_id, old_ref, reason);
            log(message.c_str());
            return 0;
        };
        log(std::format("resource probe requested: kind={} in_game={} template={:08X} old={:08X}\n", kind, in_game, form_id, old_ref).c_str());
        if (!in_game) return fail("game session not ready");
        if (kind > 1 || !plugin || !name || !*name || std::strlen(name) > 256) return fail("invalid request");
        const auto player = RE::PlayerCharacter::GetSingleton();
        const auto data = RE::TESDataHandler::GetSingleton();
        if (!data || !player || !player->GetParentCell()) return fail("player or cell unavailable");
        if (player->IsInCombat()) return fail("player in combat");
        const auto base_file=Wardrobe::plugin(plugin);
        auto* form = data->LookupForm(form_id, base_file);
        if (!form) {
            log(std::format("resource probe lookup failed: plugin={} local={:08X}\n", plugin, form_id).c_str());
            return fail("template lookup failed");
        }
        auto* base = form->As<RE::TESBoundObject>();
        if (!base) return fail("template is not a bound object");
        if (kind == 0 && !form->As<RE::TESNPC>()) return fail("template is not NPC");
        if (kind == 1 && form->GetFormType() != RE::FormType::Misc) return fail("paper template is not Misc");
        if (old_ref) {
            auto* existing = RE::TESForm::LookupByID<RE::TESObjectREFR>(old_ref);
            if (!existing || !existing->IsDynamicForm() || existing->IsDeleted() ||
                existing->IsMarkedForDeletion() || existing->GetBaseObject() != base) return fail("saved reference missing or mismatched; refusing duplicate spawn");
            if (kind == 1) existing->SetActivationBlocked(true);
            return old_ref;
        }
        auto placed = player->PlaceObjectAtMe(base, true);
        if (!placed) return fail("PlaceObjectAtMe returned null");
        if (!placed->IsDynamicForm()) return fail("created reference is not dynamic");
        if (kind == 0 && !placed->As<RE::Actor>()) {
            placed->Disable(); placed->SetDelete(true);
            return fail("created reference is not Actor");
        }
        if (!placed->SetDisplayName(RE::BSFixedString(name), false)) {
            placed->Disable(); placed->SetDelete(true);
            return fail("SetDisplayName failed");
        }
        if (kind == 1) placed->SetActivationBlocked(true);
        auto pos = player->GetPosition();
        pos.x += kind == 0 ? 120.0f : 60.0f;
        pos.z += kind == 0 ? 0.0f : 30.0f;
        placed->SetPosition(pos);
        if(kind==0)Wardrobe::apply(*placed->As<RE::Actor>(),plugin);
        log(std::format("resource probe created: kind={} reference={:08X}\n", kind, placed->GetFormID()).c_str());
        return placed->GetFormID();
    } catch (...) { log("resource probe: C++ exception\n"); return 0; }
}

void report_ui_end(const UiRequest& request, bool completed) noexcept {
    if (!in_game || request.epoch != generation.load()) return;
    try {
        // Operation IDs are validated when enqueued. Use the keyed reply to avoid
        // ever dismissing a newer Rust operation with an old Magelight event.
        const auto argument = request.command == 1 ?
            std::format("{{\"operation\":\"{}\",\"choice\":null,\"failed\":{}}}", request.operation,!completed) : request.operation;
        char* raw{};
        ntr_bridge_v1(state, request.command == 1 ? 8 : (completed ? 13 : 14),
            reinterpret_cast<const uint8_t*>(argument.data()), argument.size(), &raw);
        ntr_string_free_v1(raw);
    } catch (...) { log("[scene] could not report UI completion\n"); }
}

void clear_active_ui() noexcept {
    if (!active_ui) return;
    const auto command = active_ui->command;
    active_ui.reset();
    if (command == 11) {
        dialogue_token.store(0);
        dialogue_until.reset();
        if (dialogue_view) {
            api->InteropCall(dialogue_view, "ntrDialogueState", "null");
            api->ShowView(dialogue_view, false);
        }
        return;
    }
    choice_presented = false;
    if (scene_view) {
        api->InteropCall(scene_view, "ntrSceneState", "null");
        api->ShowView(scene_view, false);
    }
    if (choice_mode == ChoiceMode::requested) {
        // Until cancellation succeeds or the host answers, don't let another
        // choice use this view: host events carry a ViewId, not a request ID.
        const bool canceled = api->QueryCapability("uimodecancel") == 1 &&
            api->CancelUIModeRequest(mod) == Result::Ok;
        choice_mode = canceled ? ChoiceMode::idle : ChoiceMode::canceling;
    } else if (choice_mode == ChoiceMode::entered) {
        // An exit may already be queued for delivery even if ownership is gone.
        choice_mode = ChoiceMode::closing;
        if (api->GetUIModeOwner() == mod) api->ReleaseUIMode(mod);
    } else {
        choice_mode = ChoiceMode::idle;
    }
}

void finish_active_ui(bool completed, const char* message) noexcept {
    if (!active_ui) return;
    const auto request = std::move(*active_ui);
    Diag::event(completed?3:1,"ui.end","op={} success={} reason={}",request.operation,completed,message);
    clear_active_ui();
    log(message);
    report_ui_end(request, completed);
}

void cancel_ui(uint32_t command, std::string_view operation) noexcept {
    if (operation.empty()) return;
    if (active_ui && active_ui->command == command && active_ui->operation == operation) {
        clear_active_ui();
        log("[scene] active UI request canceled\n");
    }
    const auto removed = std::erase_if(ui_queue, [&](const UiRequest& request) {
        return request.command == command && request.operation == operation;
    });
    if (removed) log("[scene] queued UI request canceled\n");
}

std::string_view choice_operation(std::string_view payload, std::string_view detail) noexcept {
    if (!detail.empty()) return detail;
    // Older Rust callers pass an empty detail and use compact serde_json output.
    constexpr std::string_view key = "\"operation\":\"";
    const auto start = payload.find(key);
    if (start == std::string_view::npos) return {};
    payload.remove_prefix(start + key.size());
    const auto end = payload.find('"');
    return end == std::string_view::npos ? std::string_view{} : payload.substr(0, end);
}

bool enqueue_ui(uint32_t command, uint32_t actor, uint32_t target, const char* text,
                std::string_view operation, std::chrono::milliseconds duration = {}) {
    if (operation.empty() || operation.size() > 128 ||
        operation.find_first_not_of("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_") != std::string_view::npos) return false;
    if (ui_queue.size() + (active_ui ? 1 : 0) >= ui_queue_limit) {
        log("[scene] UI queue full; request rejected\n");
        return false;
    }
    ui_queue.push_back({command, actor, target, text, std::string(operation), duration,
                        generation.load(), UiClock::now() + ui_queue_ttl});
    Diag::event(3,"ui.queue","op={} kind={} speaker={:08X} target={:08X} waiting={}",operation,command,actor,target,ui_queue.size());
    log(command == 1 ? "[scene] choice queued\n" : "[scene] dialogue queued\n");
    // Nonzero reserves this operation under the existing Rust ABI. Presentation
    // and completion run later, outside the Rust-to-native call stack.
    return true;
}

RE::Actor* dialogue_speaker(const UiRequest& request, RE::PlayerCharacter& player,
                           RE::TESObjectREFR*& listener) noexcept {
    auto* speaker = RE::TESForm::LookupByID<RE::Actor>(request.actor);
    listener = request.target ? RE::TESForm::LookupByID<RE::TESObjectREFR>(request.target) : &player;
    if (!speaker || speaker->IsDeleted() || speaker->IsMarkedForDeletion() || speaker->IsDisabled() || speaker->IsDead() ||
        !listener || listener->IsDeleted() || listener->IsMarkedForDeletion() || listener->IsDisabled() ||
        speaker->GetParentCell() != player.GetParentCell() || listener->GetParentCell() != player.GetParentCell()) return nullptr;
    return speaker;
}

void present_choice() noexcept {
    if (!active_ui || active_ui->command != 1 || choice_mode != ChoiceMode::entered || !choice_dom_ready) return;
    api->InteropCall(scene_view, "ntrSceneState", active_ui->payload.c_str());
    if (!choice_presented) log("[scene] choice presented\n");
    choice_presented = true;
}

void tick_ui(RE::PlayerCharacter& player, bool world_available) noexcept {
    const auto now = UiClock::now();
    while (!ui_queue.empty() && now >= ui_queue.front().expires) {
        const auto expired = std::move(ui_queue.front());
        ui_queue.pop_front();
        log("[scene] queued UI request expired\n");
        report_ui_end(expired, false);
    }
    if (!active_ui && choice_mode == ChoiceMode::idle && !ui_queue.empty()) {
        active_ui.emplace(std::move(ui_queue.front()));
        ui_queue.pop_front();
        ui_load_deadline = {};
    }
    if (!active_ui) return;
    auto& request = *active_ui;
    if (request.epoch != generation.load()) { clear_active_ui(); return; }
    if (request.command == 1) {
        if (choice_failed || !scene_view) { finish_active_ui(false, "[scene] choice view unavailable\n"); return; }
        if (choice_mode != ChoiceMode::idle) {
            if (!choice_presented && now >= ui_load_deadline)
                finish_active_ui(false, "[scene] choice view did not become ready\n");
            return;
        }
    } else {
        if (dialogue_failed || !dialogue_view) { finish_active_ui(false, "[scene] dialogue view unavailable\n"); return; }
        if (dialogue_until) {
            if (!world_available) return;
            RE::TESObjectREFR* listener{};
            if (!dialogue_speaker(request, player, listener)) finish_active_ui(false, "[scene] dialogue participants unavailable\n");
            else if (now >= *dialogue_until && !api->IsUIModeActive()) finish_active_ui(true, "[scene] dialogue completed\n");
            return;
        }
    }
    if (now >= request.expires) { finish_active_ui(false, "[scene] queued UI request expired\n"); return; }
    if (!world_available || api->IsUIModeActive() || api->GetUIModeOwner() != 0) return;
    if (request.command == 1) {
        const auto result = api->RequestUIMode(scene_view, kUIModeFlagNone);
        if (result == Result::Busy || result == Result::NotReady) return;
        if (result != Result::Ok) { finish_active_ui(false, "[scene] choice UI request rejected\n"); return; }
        choice_mode = ChoiceMode::requested;
        ui_load_deadline = now + ui_load_timeout;
        return;
    }
    if (!dialogue_dom_ready) {
        if (ui_load_deadline == UiClock::time_point{}) {
            ui_load_deadline = now + ui_load_timeout;
            api->ShowView(dialogue_view, true);
        } else if (now >= ui_load_deadline) {
            finish_active_ui(false, "[scene] dialogue view did not become ready\n");
        }
        return;
    }
    RE::TESObjectREFR* listener{};
    auto* speaker = dialogue_speaker(request, player, listener);
    if (!speaker) { finish_active_ui(false, "[scene] queued dialogue participants unavailable\n"); return; }
    const auto delta = listener->GetPosition() - speaker->GetPosition();
    if (speaker != &player && !SexLabBridge::ControlsActor(speaker->GetFormID()) &&
        !speaker->IsInCombat() && !speaker->GetCurrentScene() &&
        speaker->Is3DLoaded() && delta.x * delta.x + delta.y * delta.y > 1.0f) {
        constexpr float turn = 6.28318530718f;
        speaker->SetRotationZ(std::fmod(std::atan2(delta.x, delta.y) + turn, turn));
    }
    const auto* name = speaker->GetDisplayFullName();
    api->InteropCall(dialogue_view, "ntrDialogueSpeaker", name ? name : "");
    api->InteropCall(dialogue_view, "ntrDialogueState", request.payload.c_str());
    api->ShowView(dialogue_view, true);
    Diag::event(3,"ui.subtitle","op={} speaker={:08X} target={:08X} sexlab_owned={} duration_ms={}",
        request.operation,request.actor,request.target,SexLabBridge::ControlsActor(request.actor),request.duration.count());
    dialogue_until = now + request.duration;
    static uint64_t next_token = 0;
    dialogue_token.store(++next_token);
    log("[scene] dialogue presented\n");
}

bool parse_distance(std::string_view value, double& result) noexcept {
    if (value.empty()) return false;
    const auto end = value.data() + value.size();
    const auto parsed = std::from_chars(value.data(), end, result);
    return parsed.ec == std::errc{} && parsed.ptr == end && std::isfinite(result);
}

bool actor_location_tag(const RE::Actor& actor, std::string_view tag) {
    const auto* cell = actor.GetParentCell();
    if (!cell) return false;
    const bool camp = tag == "LOC_CAMP";
    if (camp && cell->IsInteriorCell()) return false;
    if (!camp && tag != "LOC_HOME" && tag != "LOC_INN" && tag != "LOC_TAVERN" &&
        tag != "LOC_TEMPLE" && tag != "LOC_CASTLE" && tag != "LOC_DUNGEON" && tag != "LOC_WORK") return false;

    bool wilderness = true;
    // Mod-added locations can inherit their semantics from a parent. Bound
    // the traversal in case a plugin introduces a circular location chain.
    auto* location = actor.GetCurrentLocation();
    for (unsigned depth = 0; location && depth < 16; ++depth, location = location->parentLoc) {
        const auto has = [&](std::string_view keyword) { return location->HasKeywordString(keyword); };
        if (tag == "LOC_HOME" && has("LocTypePlayerHouse")) return true;
        if ((tag == "LOC_INN" || tag == "LOC_TAVERN") && (has("LocTypeInn") || has("LocTypeTavern"))) return true;
        if (tag == "LOC_TEMPLE" && has("LocTypeTemple")) return true;
        if (tag == "LOC_CASTLE" && (has("LocTypeCastle") || has("LocTypeJarlsLonghouse") || has("LocTypeJarlCastle") || has("LocTypePalace"))) return true;
        if (tag == "LOC_DUNGEON" && (has("LocTypeDungeon") || has("LocTypeJail"))) return true;
        if (tag == "LOC_WORK" && (has("LocTypeStore") || has("LocTypeFarm") || has("LocTypeMine") ||
            has("LocTypeBlacksmith") || has("LocTypeWorkshop"))) return true;
        if (camp) {
            if (has("LocTypeCamp") || has("LocTypeBanditCamp") || has("LocTypeMilitaryCamp") ||
                has("LocTypeForswornCamp") || has("LocTypeGiantCamp") || has("LocTypeHunterCamp")) return true;
            if (has("LocTypeHabitation") || has("LocTypeCity") || has("LocTypeTown") || has("LocTypeSettlement") ||
                has("LocTypeDwelling") || has("LocTypePlayerHouse") || has("LocTypeInn") || has("LocTypeStore") ||
                has("LocTypeFarm") || has("LocTypeMine") || has("LocTypeDungeon") || has("LocTypeMilitaryFort") ||
                has("LocTypeOrcStronghold")) wilderness = false;
        }
    }
    return camp && wilderness && !location;
}

auto ground_rays(RE::bhkWorld* world) {
    const auto scale=RE::bhkWorld::GetWorldScale();
    return [world,scale](RE::NiPoint3 from,RE::NiPoint3 to){
        RE::bhkPickData hit{};
        hit.rayInput.from=RE::hkVector4(from*scale);
        hit.rayInput.to=RE::hkVector4(to*scale);
        hit.rayInput.filterInfo=static_cast<uint32_t>(RE::COL_LAYER::kLOS);
        hit.ray=hit.rayInput.to-hit.rayInput.from;
        world->PickObject(hit);
        return hit.rayOutput.hitFraction;
    };
}
std::optional<RE::NiPoint3> standing_spot(RE::TESObjectREFR& target) {
    auto* cell=target.GetParentCell();
    auto* world=cell ? cell->GetbhkWorld():nullptr;
    if(!world)return {};
    const auto origin=target.GetPosition();
    const auto cast=ground_rays(world);
    for(int i=0;i<8;++i){
        auto angle=target.GetAngleZ()+i*0.78539816f;
        auto p=origin+RE::NiPoint3{100.f*std::sin(angle),100.f*std::cos(angle),0};
        const RE::NiPoint3 high{0,0,70}, low{0,0,38};
        if(cast(origin+high,p+high)<1.f)continue;
        const auto f=cast(p+low,p-low);
        if(!(f>0.f && f<1.f))continue;
        p.z+=40.f-76.f*f;
        if(cast(p+RE::NiPoint3{0,0,5},p+RE::NiPoint3{0,0,135})>=1.f)return p;
    }
    return {};
}

using Entrance::Point;
Point point(RE::NiPoint3 p){return {p.x,p.y,p.z};}
std::optional<Point> return_marker(RE::TESObjectREFR& door,RE::ExtraTeleport& link){
    auto other=link.teleportData->linkedDoor.get();
    if(!other||other->IsDeleted()||other->IsDisabled())return {};
    auto* back=other->extraList.GetByType<RE::ExtraTeleport>();
    if(!back||!back->teleportData||back->teleportData->linkedDoor.get().get()!=&door)return {};
    return point(back->teleportData->position);
}
std::optional<Point> portal_center(RE::TESObjectREFR& door,RE::TESObjectCELL& cell){
    auto* extra=door.extraList.GetByType<RE::ExtraNavMeshPortal>();
    auto* list=cell.GetRuntimeData().navMeshes;
    if(!extra||!list)return {};
    // The union can be an unresolved form ID. Never dereference it directly.
    std::uintptr_t key{};
    std::memcpy(&key,&extra->portal.nav,sizeof(key));
    const auto index=extra->portal.triIndex;
    for(const auto& mesh:list->navMeshes){
        if(!mesh || (key!=reinterpret_cast<std::uintptr_t>(mesh.get())&&key!=mesh->GetFormID()))continue;
        if(index>=mesh->triangles.size())return {};
        const auto& tri=mesh->triangles[index];
        if(tri.triangleFlags.any(RE::BSNavmeshTriangle::TriangleFlag::kDeleted))return {};
        RE::NiPoint3 center{};
        for(auto v:tri.vertices){
            if(v>=mesh->vertices.size())return {};
            center+=mesh->vertices[v].location;
        }
        return point(center*(1.f/3.f));
    }
    return {};
}
struct Arrival { uint32_t door,cell; RE::NiPoint3 spot; };
// Command 29 and the next actor placement happen synchronously in bind_participant.
// Only carry coordinates across that one call; no retained game pointers.
thread_local std::optional<Arrival> next_arrival;
uint32_t select_entrance(RE::Actor& subject,RE::TESObjectCELL& cell,std::string_view run,uint32_t exclude=0){
    const auto pos=point(subject.GetPosition());
    auto trace=[&](std::string_view topic,const std::string& message){
        if(!run.empty())Diag::write(2,"verify.live",std::format("run={} {} {}",run,topic,message),true);
        else Diag::write(2,topic,message);
    };
    auto* world=cell.GetbhkWorld();
    if(!world){trace("visit.entrance","door=00000000 reason=no_physics");return 0;}
    const auto ray=ground_rays(world);
    auto cast=[&](Point p,Point q){return ray({p.x,p.y,p.z},{q.x,q.y,q.z});};
    // Do not query ownership, handles, navigation or Havok under the cell spinlock.
    std::vector<uint32_t> doors;
    cell.ForEachReference([&](RE::TESObjectREFR* r){
        if(r&&r->GetBaseObject()&&r->GetBaseObject()->Is(RE::FormType::Door))doors.push_back(r->GetFormID());
        return RE::BSContainer::ForEachResult::kContinue;
    });
    std::sort(doors.begin(),doors.end());
    float best=std::numeric_limits<float>::max();
    std::optional<Arrival> chosen;
    for(auto id:doors){
        if(id==exclude)continue;
        auto* r=RE::TESForm::LookupByID<RE::TESObjectREFR>(id);
        if(!r||r->GetParentCell()!=&cell||r->IsDeleted()||r->IsMarkedForDeletion())continue;
        const auto origin=point(r->GetPosition());
        auto* extra=r->extraList.GetByType<RE::ExtraTeleport>();
        const auto reason=!extra||!extra->teleportData?"no_teleport":r->IsDisabled()?"disabled":
            !Entrance::in_range(origin,pos)?"range":r->IsLocked()?"locked":
            r->IsActivationBlocked()?"activation_blocked":r->IsOffLimits()?"off_limits":nullptr;
        const auto label=std::format("ref={:08X} distance={:.0f} dz={:.0f}",id,Entrance::distance(pos,origin),origin.z-pos.z);
        if(reason){trace("visit.candidate",std::format("{} reject={}",label,reason));continue;}
        const auto marker=return_marker(*r,*extra);
        const auto portal=portal_center(*r,cell);
        Entrance::Stats stats;
        auto landing=Entrance::find(origin,pos,marker,portal,cast,stats);
        if(!landing){
            trace("visit.candidate",std::format("{} reject=no_ground marker={} portal={} invalid={} floor={} blocked={} too_close={}",
                label,marker.has_value(),portal.has_value(),stats.invalid,stats.floor,stats.blocked,stats.close));
            continue;
        }
        auto p=landing->point;
        trace("visit.candidate",std::format("{} source={} xyz={:.1f},{:.1f},{:.1f}",label,landing->source,p.x,p.y,p.z));
        // Prefer authored landings over a ray-only fallback, and avoid a short exit.
        float score=Entrance::distance(pos,p)+(std::string_view(landing->source)=="floor_probe"?3000.f:0.f)
            +(Entrance::distance(pos,origin)<300.f?6000.f:0.f);
        if(score<best){
            best=score;
            chosen=Arrival{id,cell.GetFormID(),{p.x,p.y,p.z}};
        }
    }
    const auto door=chosen?chosen->door:0u;
    trace(exclude?"visit.alternate":"visit.entrance",std::format("subject={:08X} cell={:08X} doors={} door={:08X}",
        subject.GetFormID(),cell.GetFormID(),doors.size(),door));
    if(!exclude)next_arrival=chosen;
    return door;
}
uint32_t scene_native(uint32_t cmd, uint32_t a, uint32_t b, const char* text, const char* detail) noexcept {
    try {
        const auto arrival=std::exchange(next_arrival,std::nullopt);
        if(cmd==26){
            const unsigned next=a&255;
            const bool hud=(a&256)!=0, zh=(a&512)!=0;
            const auto previous=Diag::level.load();
            if(next!=previous || hud!=monitor_enabled || trace_local!=b || trace_plugin!=text || monitor_zh!=zh){
                Diag::configure(next);
                monitor_enabled=hud;Diag::hud=hud;monitor_zh=zh;
                trace_local=b;trace_plugin=text;
                // The first enabled save may be loaded long after plugin startup.
                static bool announced=false;
                if(next>=2 && !announced){
                    Diag::event(2,"startup","NTRFramework " NTR_VERSION " Skyrim {} revision={}",REL::Module::get().version().string("."),plugin_info.pluginVersion);
                    announced=true;
                }else if(next>=2 && previous<2){
                    Diag::write(2,"session","logging resumed");
                }
                Diag::event(2,"config","level={} hud={} target={}:{:06X}",next,hud,trace_plugin,b);
            }
            return 1;
        }
        if(cmd==27){Diag::write(a,detail,text,std::string_view(detail).starts_with("verify."));return 1;}
        if (cmd == 7) { log(std::format("[scene] {}\n", text ? text : "").c_str()); return 1; }
        if (cmd == 8 || cmd == 12) { if (text) cancel_ui(cmd == 8 ? 1 : 11, text); return 1; }
        if(cmd==45){Encounter::clear();return 1;}
        if (!in_game) return 0;
        if(cmd==43)return Encounter::begin(a,b,text,detail);
        if(cmd==44)return Encounter::poll();
        if(cmd==46)return Encounter::stat(RE::TESForm::LookupByID<RE::Actor>(a),text);
        if (cmd == 14) return SexLabBridge::Available();
        if (cmd == 15) {
            const bool ok=text && detail && SexLabBridge::Request(text, {}, detail);
            Diag::event(ok?2:1,"sexlab.request","op={} actors={} accepted={}",text?text:"",detail?detail:"",ok);
            return ok;
        }
        if (cmd == 16) return text && SexLabBridge::Stop(text);
        if (cmd == 19) {
            return text && detail && TravelBridge::Request(a, b, text, detail);
        }
        if (cmd == 20) return text && TravelBridge::Stop(text);
        if (cmd == 21) return TravelBridge::Available();
        auto* data = RE::TESDataHandler::GetSingleton();
        auto* player = RE::PlayerCharacter::GetSingleton();
        if (!data || !player || !player->GetParentCell()) return 0;
        auto ref = [](uint32_t id) { return RE::TESForm::LookupByID<RE::TESObjectREFR>(id); };
        auto live = [](RE::TESObjectREFR* r) { return r && !r->IsDeleted() && !r->IsMarkedForDeletion(); };
        switch (cmd) {
        case 49: {
            auto* actor=RE::TESForm::LookupByID<RE::Actor>(a);
            auto* cell=data->LookupForm<RE::TESObjectCELL>(b,text);
            if(!cell||!live(actor)||!actor->GetParentCell())return 0;
            return actor->GetParentCell()==cell?1:2;
        }
        case 47: {
            auto* actor=RE::TESForm::LookupByID<RE::Actor>(a);
            auto* item=data->LookupForm<RE::TESBoundObject>(b,text);
            if(!Encounter::usable(actor)||actor->IsDead(false)||!item)return 0;
            if(!item->As<RE::TESObjectMISC>()&&!item->As<RE::AlchemyItem>()&&!item->As<RE::IngredientItem>()&&
               !item->As<RE::TESObjectWEAP>()&&!item->As<RE::TESObjectARMO>()&&!item->As<RE::TESAmmo>())return 0;
            const std::string_view args(detail);
            const auto sep=args.find(':');
            int count{};
            if(sep==args.npos || std::from_chars(args.data()+sep+1,args.data()+args.size(),count).ec!=std::errc{}||count<1||count>1000)return 0;
            const auto mode=args.substr(0,sep);
            auto filter=[&](RE::TESBoundObject& obj){return &obj==item;};
            auto items=actor->GetInventory(filter);
            auto& [amount,entry]=items[item];
            if(mode=="check")return amount>=count;
            if(actor->IsInCombat()||player->IsInCombat()||(entry&&entry->IsQuestObject()))return 0;
            if(mode=="give"){
                if(amount<0||amount>INT_MAX-count)return 0;
                actor->AddObjectToContainer(item,nullptr,count,nullptr);
                return actor->GetInventoryCounts(filter)[item]==amount+count;
            }
            if(mode!="take"||amount<count||!entry||entry->IsWorn()||entry->IsFavorited()||entry->extraLists)return 0;
            actor->RemoveItem(item,count,RE::ITEM_REMOVE_REASON::kRemove,nullptr,nullptr);
            return actor->GetInventoryCounts(filter)[item]==amount-count;
        }
        case 39: {
            // Gold001 is a fixed Skyrim.esm form. The pinned CommonLib's
            // GetGoldAmount dereferences an invalid default-object slot on SE.
            auto* gold = RE::TESForm::LookupByID<RE::TESObjectMISC>(0x0000000F);
            if (!gold || gold->IsDeleted()) return 0;
            return static_cast<uint32_t>(std::max(0, player->GetItemCount(gold)));
        }
        case 40: {
            if(!text || !detail || !SKSE::GetModCallbackEventSource()) return 0;
            const auto epoch=generation.load();
            SKSE::GetTaskInterface()->AddTask([epoch,payload=std::format("{}|{}",text,detail)] {
                if(epoch!=generation.load() || !in_game) return;
                if(auto* bus=SKSE::GetModCallbackEventSource()){
                    SKSE::ModCallbackEvent e{RE::BSFixedString("NTRFramework_Out"),RE::BSFixedString(payload.c_str()),0.f,RE::PlayerCharacter::GetSingleton()};
                    bus->SendEvent(&e);
                }
            });
            return 1;
        }
        case 38: {
            auto* anchor=ref(a);
            auto* cell=player->GetParentCell();
            if(!live(anchor)||anchor->GetParentCell()!=cell||!text)return 0;
            const bool seat=std::string_view(text)=="nearby:seat";
            std::vector<uint32_t> ids;
            cell->ForEachReferenceInRange(anchor->GetPosition(),600.f,[&](RE::TESObjectREFR* r){
                if(r&&r->GetBaseObject()&&r->GetBaseObject()->Is(seat?RE::FormType::Furniture:RE::FormType::Door))
                    ids.push_back(r->GetFormID());
                return RE::BSContainer::ForEachResult::kContinue;
            });
            uint32_t selected=0;
            float best=601.f;
            for(auto id:ids){
                auto* r=ref(id);
                if(!live(r)||r->IsDisabled()||!r->Is3DLoaded()||r->IsOffLimits()||r->IsActivationBlocked()||
                    r->HasQuestObject()||r->GetParentCell()!=cell||!r->GetBaseObject())continue;
                if(seat){
                    auto* chair=r->GetBaseObject()->As<RE::TESFurniture>();
                    if(!chair||!chair->furnFlags.any(RE::TESFurniture::ActiveMarker::kCanSit)||
                        chair->furnFlags.any(RE::TESFurniture::ActiveMarker::kCanSleep)||chair->associatedForm)continue;
                }else if(r->IsLocked()||!r->extraList.GetByType<RE::ExtraTeleport>())continue;
                auto delta=r->GetPosition()-anchor->GetPosition();
                float d=delta.Length();
                if(std::abs(delta.z)<=100.f&&(d<best||(d==best&&id<selected))){best=d;selected=id;}
            }
            return selected;
        }
        case 37: {
            auto* values=player->AsActorValueOwner();
            if(!values)return 0;
            auto sample=[&](RE::ActorValue skill){
                float v=values->GetActorValue(skill);
                return std::isfinite(v)?static_cast<unsigned>(std::clamp(v,0.f,255.f)):0u;
            };
            return 0x80000000u|sample(RE::ActorValue::kSpeech)|(sample(RE::ActorValue::kSneak)<<8)
                |(sample(RE::ActorValue::kIllusion)<<16)|(std::min<unsigned>(player->GetLevel(),127)<<24);
        }
        case 34: {
            auto* cal=RE::Calendar::GetSingleton();
            if(!cal||!std::isfinite(cal->GetHour()))return 0;
            auto* sky=RE::Sky::GetSingleton();
            const unsigned weather=!sky?0:sky->IsSnowing()?3:sky->IsRaining()?2:1;
            return 0x80000000u | (static_cast<unsigned>(cal->GetHour())%24)
                | ((cal->GetDayOfWeek()%7)<<5) | (weather<<8) | (player->IsInCombat()?1024u:0u);
        }
        case 32: {
            auto visible = [&](RE::TESObjectREFR* actor) {
                bool flag=false;
                return live(actor) && !actor->IsDisabled() && actor->Is3DLoaded() &&
                    actor->GetParentCell()==player->GetParentCell() &&
                    player->GetPosition().GetDistance(actor->GetPosition())<=600.f &&
                    player->HasLineOfSight(actor,flag);
            };
            return visible(ref(a)) && visible(ref(b));
        }
        case 33: {
            auto* subject=RE::TESForm::LookupByID<RE::Actor>(a);
            return player->IsInCombat() || (live(subject)&&subject->IsInCombat());
        }
        case 31: {
            auto* subject=RE::TESForm::LookupByID<RE::Actor>(a);
            return live(subject)&&!subject->IsDisabled()&&!subject->IsDead()&&
                subject->GetParentCell()==player->GetParentCell()&&!player->IsInCombat()&&
                !subject->IsInCombat()&&!subject->GetCurrentScene()&&!SexLabBridge::ControlsActor(a);
        }
        case 29: {
            // A real transition door provides both a grounded entrance and an exit target.
            auto* subject=RE::TESForm::LookupByID<RE::Actor>(a);
            auto* cell=player->GetParentCell();
            const auto reason=!live(subject)||subject->GetParentCell()!=cell?"subject_unavailable":
                subject->IsInCombat()||player->IsInCombat()?"combat":subject->GetCurrentScene()?"scene":
                !TravelBridge::Available()?"bridge_unavailable":nullptr;
            if(reason){
                if(text&&*text)Diag::write(2,"verify.live",std::format("run={} visit.entrance door=00000000 reason={}",text,reason),true);
                else Diag::event(2,"visit.entrance","subject={:08X} door=00000000 reason={}",a,reason);
                return 0;
            }
            return select_entrance(*subject,*cell,text?text:"");
        }
        case 30: {
            auto* door=ref(a);
            auto usable=[&](RE::TESObjectREFR* d){
                auto* link=live(d)?d->extraList.GetByType<RE::ExtraTeleport>():nullptr;
                return link&&link->teleportData&&d->GetParentCell()==player->GetParentCell()&&!d->IsDisabled()&&
                    !d->IsLocked()&&!d->IsActivationBlocked()&&!d->IsOffLimits();
            };
            if(b && (!usable(door) || (detail && *detail))){
                auto* actor=RE::TESForm::LookupByID<RE::Actor>(b);
                auto* cell=player->GetParentCell();
                if(!cell || !live(actor) || actor->GetParentCell()!=cell || actor->IsInCombat() || player->IsInCombat())return 0;
                // Exit only needs a reachable door, not a safe spawning point.
                const auto previous=detail&&*detail?std::strtoul(detail,nullptr,10):0ul;
                std::vector<uint32_t> candidates;
                cell->ForEachReference([&](RE::TESObjectREFR* r){
                    if(r&&r->GetBaseObject()&&r->GetBaseObject()->Is(RE::FormType::Door))
                        candidates.push_back(r->GetFormID());
                    return RE::BSContainer::ForEachResult::kContinue;
                });
                std::sort(candidates.begin(),candidates.end());
                const auto origin=point(actor->GetPosition());
                float best=std::numeric_limits<float>::max();
                const auto entrance=a;
                a=0;
                for(auto id:candidates){
                    if(id==entrance||id==previous)continue;
                    auto* d=ref(id);
                    if(!usable(d))continue;
                    auto linked=d->extraList.GetByType<RE::ExtraTeleport>()->teleportData->linkedDoor.get();
                    if(linked&&linked->GetFormID()==previous)continue;
                    const auto pos=point(d->GetPosition());
                    if(!Entrance::in_range(pos,origin))continue;
                    const float score=Entrance::distance(origin,pos)+3.f*std::abs(pos.z-origin.z)
                        +(portal_center(*d,*cell)?0.f:180.f);
                    if(score<best){best=score;a=id;}
                }
                if(!a)return 0;
                door=ref(a);
            }
            auto result=[&](uint32_t target,const char* reason){
                auto message=std::format("door={:08X} target={:08X} reason={}",a,target,reason);
                if(text&&*text)Diag::write(2,"verify.live",std::format("run={} visit.exit {}",text,message),true);
                else Diag::write(2,"visit.exit",message);
                return target;
            };
            if(!live(door)||door->GetParentCell()!=player->GetParentCell())return result(0,"door_unavailable");
            if(door->IsDisabled()||door->IsLocked()||door->IsActivationBlocked()||door->IsOffLimits())
                return result(0,"door_restricted");
            auto* extra=door->extraList.GetByType<RE::ExtraTeleport>();
            if(!extra||!extra->teleportData)return result(0,"no_teleport");
            auto other=extra->teleportData->linkedDoor.get();
            if(live(other.get())&&other->GetParentCell()&&other->GetParentCell()->IsAttached()&&
                !other->IsDisabled()&&!other->IsLocked()&&!other->IsActivationBlocked()&&!other->IsOffLimits())
                return result(other->GetFormID(),"linked_door");
            return result(a,"local_door");
        }
        case 36: {
            auto* actor=RE::TESForm::LookupByID<RE::Actor>(a);
            return live(actor)&&actor!=player&&!actor->IsDynamicForm()&&actor->GetRace()&&!actor->IsChild()&&
                !actor->IsDead()&&!actor->IsDisabled()&&!actor->IsInCombat()&&!player->IsInCombat()&&
                actor->Is3DLoaded()&&actor->GetParentCell()==player->GetParentCell()&&
                !actor->IsOnMount()&&!actor->HasQuestObject()&&!actor->GetCurrentScene()&&
                actor->GetPosition().GetDistance(player->GetPosition())<=600.f;
        }
        case 24: {
            auto* actor=RE::TESForm::LookupByID<RE::Actor>(a);
            return live(actor) && !actor->IsDisabled() && !actor->IsDead() && !actor->IsInCombat() &&
                !actor->GetCurrentScene() && !TravelBridge::ControlsActor(a) && !SexLabBridge::ControlsActor(a) && reserved.insert(a).second;
        }
        case 25:
        case 35: {
            auto* actor=RE::TESForm::LookupByID<RE::Actor>(a);
            auto* process=live(actor)?actor->GetActorRuntimeData().currentProcess:nullptr;
            const std::string_view cue=text?text:"";
            if(cmd==25||cue=="clearLook"){
                if(cmd==25)release_direction(actor,a);
                if(directed_gaze.erase(a)&&process&&actor->Is3DLoaded())process->ClearActionHeadtrackTarget(false);
                return cmd==25?reserved.erase(a)!=0:reserved.contains(a);
            }
            if(!b){
                if(!reserved.contains(a)||!Encounter::usable(actor)||!actor->IsDynamicForm()||actor->IsDead(false)||
                    actor->IsInCombat()||actor->GetCurrentScene()||TravelBridge::ControlsActor(a)||SexLabBridge::ControlsActor(a))return 0;
                if(cue=="hold"){
                    if(held_ai.insert(a).second)actor->InitiateDoNothingPackage();
                    return 1;
                }
                if(cue=="resume"){
                    if(held_ai.erase(a))actor->EvaluatePackage(true,false);
                    return 1;
                }
                if(cue=="draw"||cue=="sheathe"){
                    if(cue=="draw"&&!actor->AsActorState()->IsWeaponDrawn())drawn_weapon.insert(a);
                    if(cue=="sheathe")drawn_weapon.erase(a);
                    actor->DrawWeaponMagicHands(cue=="draw");
                    return 1;
                }
                if(cue=="stopIdle"){
                    if(directed_idle.erase(a))actor->NotifyAnimationGraph("IdleForceDefaultState");
                    return 1;
                }
                if((cue=="wave"||cue=="clap")&&actor->NotifyAnimationGraph(cue=="wave"?"IdleWave":"IdleApplaud2")){
                    directed_idle.insert(a);return 1;
                }
                return 0;
            }
            auto* target=ref(b);
            if(!reserved.contains(a)||!process||actor==player||actor->IsChild()||actor->IsDead()||
               actor->IsDisabled()||!actor->Is3DLoaded()||actor->GetCurrentScene()||actor->IsInCombat()||
               actor->GetParentCell()!=player->GetParentCell()||player->IsInCombat()||a==b||
               SexLabBridge::ControlsActor(a)||TravelBridge::ControlsActor(a)||!live(target)||
               !target->Is3DLoaded()||target->IsDisabled()||target->GetParentCell()!=actor->GetParentCell())return 0;
            auto p=target->GetPosition();
            auto delta=p-actor->GetPosition();
            if(!Entrance::finite(point(p))||delta.Length()>600.f)return 0;
            if(cue=="sit"){
                auto* chair=target->GetBaseObject()?target->GetBaseObject()->As<RE::TESFurniture>():nullptr;
                if(!actor->IsDynamicForm()||!chair||!chair->furnFlags.any(RE::TESFurniture::ActiveMarker::kCanSit)||
                    chair->furnFlags.any(RE::TESFurniture::ActiveMarker::kCanSleep)||chair->associatedForm||
                    target->IsOffLimits()||target->IsActivationBlocked()||target->HasQuestObject()||
                    delta.Length()>140.f||actor->GetOccupiedFurniture().get())return 0;
                return target->ActivateRef(actor,0,nullptr,1,true);
            }
            if(!target->As<RE::Actor>())return 0;
            if(cue=="face"&&!actor->GetOccupiedFurniture().get()){
                actor->SetRotationZ(std::atan2(delta.x,delta.y));return 1;
            }
            if(cue=="look"&&!process->GetHeadtrackTarget().get()){
                p.z+=60.f;process->SetHeadtrackTarget(actor,p);directed_gaze.insert(a);return 1;
            }
            return 0;
        }
        case 28:
        case 23: {
            // Check the stable reference without loading a cell or assigning an AI package.
            auto* actor = text ? data->LookupForm<RE::Actor>(a, text) : nullptr;
            if(!live(actor)||actor->IsDisabled()||actor->IsDead()||!actor->GetRace()||actor->IsChild())return 0;
            if(cmd==28)return actor->GetParentCell()?actor->GetParentCell()->GetFormID():0;
            if(!actor->GetParentCell())return 1;
            // Bit order mirrors content::LOCATIONS. No forced cell loads.
            uint32_t mask=3,bit=4;
            for(auto tag:{"LOC_INN","LOC_TAVERN","LOC_HOME","LOC_TEMPLE","LOC_CASTLE","LOC_DUNGEON","LOC_WORK","LOC_CAMP"}){
                if(actor_location_tag(*actor,tag))mask|=bit;
                bit<<=1;
            }
            return mask;
        }
        case 22: {
            auto* npc = text ? data->LookupForm<RE::TESNPC>(a, text) : nullptr;
            if (!npc || !detail || !npc->race || npc->race->IsChildRace() || npc->IsEssential() || npc->IsProtected()) return 0;
            if (npc->IsUnique() && !(npc->GetFormID() == 0x1750C && _stricmp(text, "Skyrim.esm") == 0)) return 0;
            std::string_view spec(detail);
            const auto first = spec.find('|'), last = spec.rfind('|');
            if (first == last) return 0;
            const auto sex = spec.substr(0, first);
            if (!sex.empty() && sex != (npc->GetSex() == RE::SEX::kFemale ? "female" : "male")) return 0;
            const auto matches = [](std::string_view list, RE::TESForm* form) {
                if (list.empty()) return true;
                const auto* id = form ? form->GetFormEditorID() : nullptr;
                if (!id || !*id) return false;
                while (!list.empty()) {
                    const auto end = list.find(',');
                    if (list.substr(0, end) == id) return true;
                    if (end == std::string_view::npos) break;
                    list.remove_prefix(end + 1);
                }
                return false;
            };
            return matches(spec.substr(first + 1, last - first - 1), npc->race) &&
                   matches(spec.substr(last + 1), npc->GetVoiceType());
        }
        case 0: {
            auto* speaker = a ? ref(a) : nullptr;
            if (a && !live(speaker)) return 0;
            const auto* name = speaker ? speaker->GetDisplayFullName() : nullptr;
            const auto line = name && *name ? std::format("{}: {}", name, text) : std::string(text);
            RE::DebugNotification(line.c_str());
            return 1;
        }
        case 1: {
            if (!scene_view || !text) return 0;
            const auto length = strnlen_s(text, limit + 1);
            if (length == 0 || length > limit) return 0;
            const auto operation = choice_operation(std::string_view(text, length), detail ? detail : "");
            return enqueue_ui(1, 0, 0, text, operation) ? 1 : 0;
        }
        case 2: case 3: {
            auto* target = ref(b);
            auto* form = data->LookupForm(a, Wardrobe::plugin(text));
            auto* base = form ? form->As<RE::TESBoundObject>() : nullptr;
            if (!base || !live(target) || target->GetParentCell() != player->GetParentCell() || player->IsInCombat()) return 0;
            if (cmd == 2) {
                const auto* npc = form->As<RE::TESNPC>();
                // The verified smoke-test preset is flagged Unique in Skyrim.esm (ACBS 0x34).
                // Do not extend the exception to any other unique NPC or modify the base record.
                const bool verified_preset = form->GetFormID() == 0x1750C && _stricmp(std::string(Wardrobe::plugin(text)).c_str(), "Skyrim.esm") == 0;
                if (!npc || !npc->race || npc->race->IsChildRace() || (npc->IsUnique() && !verified_preset) || npc->IsEssential() || npc->IsProtected() || !*detail || std::strlen(detail) > 256) {
                    log("[scene] spawn rejected: NPC template or display name failed validation\n");
                    return 0;
                }
            } else if (form->GetFormID() != 0x33761 || form->GetFormType() != RE::FormType::Misc) return 0;
            if (std::strlen(detail) > 256) return 0;
            const bool at_door=cmd==2&&arrival&&arrival->door==b&&arrival->cell==player->GetParentCell()->GetFormID();
            auto spot=at_door?std::optional<RE::NiPoint3>{arrival->spot}:
                cmd==2?standing_spot(*target):std::optional<RE::NiPoint3>{target->GetPosition()};
            if(!spot){Diag::event(1,"resource.reject","no clear ground target={:08X} base={}:{:06X}",b,text,a);return 0;}
            auto placed = target->PlaceObjectAtMe(base, true);
            if (!placed || !placed->IsDynamicForm()){
                Diag::event(1,"resource.reject","placement failed target={:08X} base={}:{:06X}",b,text,a);
                return 0;
            }
            if ((cmd == 2 && !placed->As<RE::Actor>()) ||
                (*detail && !placed->SetDisplayName(RE::BSFixedString(detail), false))) {
                Diag::event(1,"resource.reject","wrong type or display name failed ref={:08X} base={}:{:06X}",placed->GetFormID(),text,a);
                placed->Disable(); placed->SetDelete(true); return 0;
            }
            auto pos = *spot;
            if (cmd == 3) {
                // Skyrim heading is clockwise from +Y. Avoid a fixed world-axis offset
                // that can put the note on the other side of the doorway wall.
                const auto heading = target->GetAngleZ();
                pos.x += 65.0f * std::sin(heading);
                pos.y += 65.0f * std::cos(heading);
                pos.z += 45.0f;
                placed->SetActivationBlocked(true);
            }
            placed->SetPosition(pos);
            if(cmd==2)Wardrobe::apply(*placed->As<RE::Actor>(),text);
            Diag::event(3,"resource.spawn","ref={:08X} base={}:{:06X} target={:08X}",placed->GetFormID(),Wardrobe::plugin(text),a,b);
            if (cmd == 3) {
                log(std::format("[scene] note placed: ref={:08X} cell={:08X} position=({:.1f},{:.1f},{:.1f})\n",
                    placed->GetFormID(), target->GetParentCell()->GetFormID(), pos.x, pos.y, pos.z).c_str());
            }
            return placed->GetFormID();
        }
        case 41: {
            auto* actor=RE::TESForm::LookupByID<RE::Actor>(a);
            auto* expected=data->LookupForm(b,text);
            return live(actor) && actor->IsDynamicForm() && actor->GetRace() && expected && actor->GetBaseObject()==expected &&
                !actor->IsChild() && !actor->IsDisabled() && !actor->IsDead();
        }
        case 42: // Persistent actor: do not discard ownership on an inconclusive lookup.
        case 4: {
            auto defer=[&](const char* reason){Diag::event(2,"resource.defer","ref={:08X} reason={}",a,reason);return 0u;};
            if(reserved.contains(a))return defer("reserved");
            if(TravelBridge::ControlsActor(a))return defer("travel");
            if(SexLabBridge::ControlsActor(a))return defer("sexlab");
            auto* object = ref(a);
            if(cmd==42 && (!object || !object->As<RE::Actor>()))return defer("unresolved_quest_npc");
            if (!live(object)) return 1;
            auto* expected = data->LookupForm(b, text);
            if (!expected || !object->IsDynamicForm() || object->GetBaseObject() != expected) return 0;
            if(auto* actor=object->As<RE::Actor>();actor && (actor->GetCurrentScene() || !SexLabBridge::CanDelete(a)))return defer("scene_or_cooldown");
            object->Disable(); object->SetDelete(true);
            Diag::event(3,"resource.delete","ref={:08X} base={}:{:06X}",a,text,b);
            return 1;
        }
        case 48:
        case 5: {
            auto* actor = ref(a); auto* target = ref(b);
            auto* npc = live(actor) ? actor->As<RE::Actor>() : nullptr;
            if (!npc || !live(target) || a == b || !npc->IsDynamicForm() || npc->IsDisabled() ||
                npc->IsDead() || npc->IsInCombat() || player->IsInCombat() || npc->GetCurrentScene() ||
                TravelBridge::ControlsActor(a) || SexLabBridge::ControlsActor(a) ||
                !actor->GetParentCell() || actor->GetParentCell() != target->GetParentCell() ||
                target->GetParentCell() != player->GetParentCell()) return 0;
            std::optional<RE::NiPoint3> spot;
            if(cmd==48){
                int x{},y{};
                if(sscanf_s(text,"%d:%d",&x,&y)!=2 || std::abs(x)>600 || std::abs(y)>600)return 0;
                auto* world=target->GetParentCell()->GetbhkWorld();
                if(!world || target->IsDisabled())return 0;
                const auto cast=ground_rays(world);
                const auto origin=target->GetPosition();
                auto p=origin+RE::NiPoint3{float(x),float(y),0};
                const RE::NiPoint3 waist{0,0,70},low{0,0,38};
                if(cast(origin+waist,p+waist)<1.f)return 0;
                const float f=cast(p+low,p-low);
                if(!(f>0.f&&f<1.f))return 0;
                p.z+=40.f-76.f*f;
                if(cast(p+RE::NiPoint3{0,0,5},p+RE::NiPoint3{0,0,135})<1.f)return 0;
                spot=p;
            }else spot=standing_spot(*target);
            if(!spot)return 0;
            auto pos=*spot;
            actor->SetPosition(pos);
            const bool moved = actor->GetParentCell() == target->GetParentCell() && actor->GetPosition().GetDistance(pos) < 20.0f;
            log(moved ? "[scene] same-cell placement verified\n" : "[scene] same-cell placement failed\n");
            return moved;
        }
        case 6: {
            auto* note = ref(a); auto* expected = data->LookupForm(b, text);
            return live(note) && note->IsDynamicForm() && expected && expected->GetFormID() == 0x33761 && note->GetBaseObject() == expected;
        }
        case 10: {
            auto* reference = ref(a);
            auto* actor = live(reference) ? reference->As<RE::Actor>() : nullptr;
            if (!actor || actor->IsDisabled() || actor->IsDead(false) || !actor->GetParentCell()) return 0;
            return b == 1 || (actor->Is3DLoaded() && actor->GetParentCell() == player->GetParentCell());
        }
        case 17: {
            auto* actor_ref = ref(a);
            auto* actor = live(actor_ref) ? actor_ref->As<RE::Actor>() : nullptr;
            auto* target = b ? ref(b) : player;
            if (!actor || actor->IsDisabled() || actor->IsDead() || !actor->Is3DLoaded() ||
                !live(target) || target->IsDisabled() || !actor->GetParentCell() ||
                actor->GetParentCell() != target->GetParentCell()) return 0;
            const std::string_view spec(detail ? detail : "");
            const auto sep = spec.find(':');
            const std::string_view radius_text = sep == std::string_view::npos ?
                std::string_view(text ? text : "") : spec.substr(0, sep);
            const auto z_text = sep == std::string_view::npos ? spec : spec.substr(sep + 1);
            double radius{}, max_z{};
            if (!parse_distance(radius_text, radius) || !parse_distance(z_text, max_z) ||
                radius <= 0.0 || max_z < 0.0) return 0;
            const auto delta = actor->GetPosition() - target->GetPosition();
            return std::abs(delta.z) < max_z &&
                std::hypot(static_cast<double>(delta.x), static_cast<double>(delta.y)) <= radius;
        }
        case 18: {
            auto* actor_ref = ref(a);
            auto* actor = live(actor_ref) ? actor_ref->As<RE::Actor>() : nullptr;
            const bool matched=text && actor && !actor->IsDisabled() && !actor->IsDead() && actor_location_tag(*actor, text);
            if(Diag::level>=3 && actor){
                auto* loc=actor->GetCurrentLocation();
                Diag::event(3,"scene.location","actor={:08X} location={:08X} required={} result={}",a,loc?loc->GetFormID():0,text?text:"",matched);
            }
            return matched;
        }
        case 11: {
            auto* speaker_ref = ref(a);
            auto* listener = b ? ref(b) : player;
            auto* speaker = live(speaker_ref) ? speaker_ref->As<RE::Actor>() : nullptr;
            if (!dialogue_view || !speaker || speaker->IsDisabled() || speaker->IsDead() ||
                speaker->GetParentCell() != player->GetParentCell() || !live(listener) || listener->IsDisabled() ||
                listener->GetParentCell() != speaker->GetParentCell() || std::strlen(text) > limit) return 0;
            const std::string_view spec(detail ? detail : "");
            const auto separator = spec.find(':');
            if (separator == std::string_view::npos || separator == 0) return 0;
            unsigned millis{};
            const auto parsed = std::from_chars(spec.data() + separator + 1, spec.data() + spec.size(), millis);
            if (parsed.ec != std::errc{} || parsed.ptr != spec.data() + spec.size() || millis < 500 || millis > 60000) return 0;
            const auto operation = spec.substr(0, separator);
            return enqueue_ui(11, a, b, text, operation, std::chrono::milliseconds(millis)) ? 1 : 0;
        }
        case 9: {
            auto* form = data->LookupForm(a, text);
            auto* object = form ? form->As<RE::TESObjectREFR>() : nullptr;
            return live(object) ? object->GetFormID() : 0;
        }
        default: return 0;
        }
    } catch (...) { log("[scene] native action failed\n"); return 0; }
}

void snapshot_nearby_actors(RE::PlayerCharacter& player, const RE::TESObjectCELL& cell) noexcept {
    try {
        const auto* follower = RE::TESForm::LookupByID<RE::TESFaction>(0x5C84E);
        const auto* potential = RE::TESForm::LookupByID<RE::TESFaction>(0x5C84D);
        const auto* married = RE::TESForm::LookupByID<RE::TESFaction>(0xC6472);
        auto* data = RE::TESDataHandler::GetSingleton();
        if (!data) return;
        const auto origin = player.GetPosition();
        std::unordered_map<const RE::BGSLocation*,std::string> locationTags;
        std::string snapshot = "[";
        // Keep actors beyond the exit threshold so Rust can distinguish movement from absence.
        auto sample=[&](RE::TESObjectREFR* ref) {
            constexpr auto next = RE::BSContainer::ForEachResult::kContinue;
            if (ref == &player || !ref->GetParentCell() || ref->IsDynamicForm()) return next;
            auto* actor = ref->As<RE::Actor>();
            if (!actor) return next;
            const bool unavailable = actor->IsDeleted() || actor->IsMarkedForDeletion() || actor->IsDisabled() || actor->IsDead();
            auto* base = actor->GetActorBase();
            if (!base || !actor->GetRace() || actor->IsChild()) return next;
            const bool adult_female = base->GetSex() == RE::SEX::kFemale;
            const bool current = actor->IsPlayerTeammate() || (follower && actor->IsInFaction(follower));
            const bool spouse = married && actor->IsInFaction(married);
            const bool recruit = potential && actor->IsInFaction(potential);
            const bool eligible = current || spouse;
            const auto distance = origin.GetDistance(actor->GetPosition());
            if (!std::isfinite(distance)) return next;

            // The reference FormID encodes the origin even when another plugin overrides it.
            const auto reference = actor->GetFormID();
            const auto index = reference >> 24;
            const bool light = index == 0xFE;
            const auto* file = light ? data->LookupLoadedLightModByIndex(static_cast<uint16_t>((reference >> 12) & 0xFFF)) :
                                       data->LookupLoadedModByIndex(static_cast<uint8_t>(index));
            if (!file || file->GetFilename().empty()) return next;
            const auto local_id = reference & (light ? 0xFFF : 0xFFFFFF);
            const auto filename = std::filesystem::path(file->GetFilename()).u8string();

            if (snapshot.size() > 1) snapshot += ',';
            snapshot += "{\"actor\":\"";
            for (const auto byte : filename) {
                if (byte == u8'"' || byte == u8'\\') snapshot += '\\';
                if (byte < 0x20) snapshot += std::format("\\u{:04X}", static_cast<unsigned>(byte));
                else snapshot += static_cast<char>(byte);
            }
            snapshot += std::format(":{:06X}\",\"reference\":{},\"distance\":{},\"eligible\":{},\"adultFemale\":{}",
                local_id, reference, distance, eligible ? "true" : "false", adult_female ? "true" : "false");
            if (const char* name = base->GetName(); name && *name && distance <= 800.0f) {
                snapshot += ",\"name\":\"";
                for (const auto c : std::string_view(name)) {
                    if (c == '"' || c == '\\') snapshot += '\\';
                    if (static_cast<unsigned char>(c) >= 0x20) snapshot += c;
                }
                snapshot += '"';
            }
            auto* relation=player.GetActorBase()?RE::BGSRelationship::GetRelationship(base,player.GetActorBase()):nullptr;
            const int rank=relation?4-static_cast<int>(relation->level.get()):0;
            snapshot+=std::format(",\"remote\":{},\"disposition\":{}",ref->GetParentCell()!=&cell,rank);
            snapshot += std::format(",\"adult\":true,\"unavailable\":{},\"follower\":{},\"spouse\":{},\"potential\":{},\"locations\":[",
                unavailable, current, spouse, recruit);
            if (!unavailable) {
                auto [it, first] = locationTags.try_emplace(actor->GetCurrentLocation());
                if (first) {
                    for (const auto* tag : {"LOC_INN","LOC_TAVERN","LOC_HOME","LOC_TEMPLE","LOC_CASTLE","LOC_DUNGEON","LOC_WORK","LOC_CAMP"}) {
                        if (!actor_location_tag(*actor, tag)) continue;
                        if (!it->second.empty()) it->second += ',';
                        it->second += std::format("\"{}\"", tag);
                    }
                }
                snapshot += it->second;
            }
            snapshot += "]}";
            return next;
        };
        if(auto* tes=RE::TES::GetSingleton();tes && !cell.IsInteriorCell())tes->ForEachReferenceInRange(&player,1800.f,sample);
        else cell.ForEachReference(sample);
        snapshot += ']';
        ntr_scene_actor_snapshot_v1(state, reinterpret_cast<const uint8_t*>(snapshot.data()), snapshot.size());
    } catch (...) { log("[scene] actor snapshot failed\n"); }
}

void monitor_tick(RE::TESObjectCELL& cell) {
    const auto now=UiClock::now();
    const auto level=Diag::level.load();
    if(level==4 && trace_local){
        auto* data=RE::TESDataHandler::GetSingleton();
        auto* actor=data?data->LookupForm<RE::Actor>(trace_local,trace_plugin):nullptr;
        static RE::NiPoint3 previous{};
        static uint32_t last_ref{},last_cell{};
        static UiClock::time_point last{};
        static uint64_t epoch{};
        if(actor && !actor->IsDeleted() && !actor->IsMarkedForDeletion()){
            auto* parent=actor->GetParentCell();
            auto* pkg=actor->Is3DLoaded()?actor->GetCurrentPackage():nullptr;
            auto* file=pkg?pkg->GetFile():nullptr;
            auto pos=actor->GetPosition();
            const auto ref=actor->GetFormID(),area=parent?parent->GetFormID():0;
            const double dt=std::chrono::duration<double>(now-last).count();
            const double speed=ref==last_ref && area==last_cell && epoch==generation.load() && dt>0 && dt<1 ? pos.GetDistance(previous)/dt : 0;
            auto* name=actor->GetDisplayFullName();
            auto* edid=pkg?pkg->GetFormEditorID():nullptr;
            static UiClock::time_point emitted{};
            static uint32_t lastPackage{},lastState{};
            const auto stateBits=(actor->Is3DLoaded()?1u:0u)|(actor->IsInCombat()?2u:0u)|(actor->IsDead()?4u:0u);
            const auto package=pkg?pkg->GetFormID():0;
            if(ref!=last_ref || area!=last_cell || epoch!=generation.load() || package!=lastPackage ||
               stateBits!=lastState || speed>=1. || now-emitted>=std::chrono::milliseconds(1500)){
            emitted=now;lastPackage=package;lastState=stateBits;
            Diag::event(4,"npc","{} ref={:08X} cell={:08X} xyz={:.0f},{:.0f},{:.0f} speed={:.1f} loaded={} combat={} dead={} package={:08X} {} {}",
                name?name:"?",ref,area,pos.x,pos.y,pos.z,speed,actor->Is3DLoaded(),actor->IsInCombat(),actor->IsDead(),pkg?pkg->GetFormID():0,
                edid?edid:"",file?file->GetFilename():std::string_view{});
            }
            previous=pos;last_ref=ref;last_cell=area;last=now;epoch=generation.load();
        }else if(now-last>=std::chrono::seconds(2)){
            Diag::event(4,"npc","unresolved {}:{:06X}",trace_plugin,trace_local);last=now;last_ref=0;
        }
    }
    if(!monitor_view||!api)return;
    bool show=monitor_enabled && level!=0;
    if(show!=monitor_visible){
        api->ShowView(monitor_view,show);
        monitor_visible=show;
    }
    if(!show)return;
    std::string payload;
    {
        std::lock_guard lock(Diag::guard);
        payload=std::format("{{\"zh\":{},\"level\":{},\"cell\":\"{:08X}\",\"queue\":{},\"stats\":\"{}\",\"travel\":\"{}\",\"npc\":\"{}\",\"warning\":\"{}\"}}",
            monitor_zh,level,cell.GetFormID(),ui_queue.size(),Diag::escape(Diag::simulation),
            now<Diag::travel_until?Diag::escape(Diag::travel):"",now<Diag::focus_until?Diag::escape(Diag::focus):"",
            Diag::io_error.load()?"Log write failed":now<Diag::warning_until?Diag::escape(Diag::warning):"");
    }
    api->InteropCall(monitor_view,"ntrMonitor",payload.c_str());
}
void tick_world() noexcept {
    try {
        if (!in_game || !scene_ready) return;
        auto* ui = RE::UI::GetSingleton();
        auto* player = RE::PlayerCharacter::GetSingleton();
        auto* time = RE::Calendar::GetSingleton();
        if (!ui || !player || !time) return;
        auto* cell = player->GetParentCell();
        const bool world_available = cell && cell->IsAttached() && !ui->IsMenuOpen("Loading Menu") &&
            !ui->IsMenuOpen("Main Menu") && !ui->GameIsPaused();
        const auto start=UiClock::now();
        TravelBridge::Tick(state,world_available);
        // Combat cleanup must continue even while a Magelight view is unavailable.
        if(world_available && !Encounter::battle.group.empty())Encounter::poll();
        if(world_available)SexLabBridge::Tick(state);
        if (api && mod) tick_ui(*player, world_available);
        if (!world_available) return;
        try{monitor_tick(*cell);}catch(...){log("[monitor] update failed\n");}
        if(!api || !mod || !view || settings_failed || !scene_view || choice_failed || dialogue_failed || !dialogue_view || !current_note.empty()){
            last_hours.reset();
            return;
        }
        const auto hours = static_cast<double>(time->GetHoursPassed());
        if (!std::isfinite(hours)) return;
        const auto elapsed = last_hours ? std::max(0.0, hours - *last_hours) : 0.0;
        last_hours = hours;
        auto* location = player->GetCurrentLocation();
        const auto now=UiClock::now();
        long long scan_us=0;
        if(now>=next_scan || previous_cell!=cell->GetFormID() || elapsed>=0.25){
            if(previous_cell!=cell->GetFormID())Diag::event(2,"world.cell","from={:08X} to={:08X} interior={} game_hours={:.3f}",previous_cell,cell->GetFormID(),cell->IsInteriorCell(),hours);
            snapshot_nearby_actors(*player,*cell);
            scan_us=std::chrono::duration_cast<std::chrono::microseconds>(UiClock::now()-now).count();
            previous_cell=cell->GetFormID();
            next_scan=now+std::chrono::milliseconds(900);
        }
        const auto rust=UiClock::now();
        ntr_scene_tick_v2(state, cell->GetFormID(), location ? location->GetFormID() : 0,
            cell->IsInteriorCell() ? 1u : 0u, elapsed);
        quest_events.drain();
        struct Perf { uint64_t epoch{}; UiClock::time_point start{}; long long count{},total{},peak{},scan{},host{}; };
        static Perf perf;
        if(!Diag::level.load()){perf={};return;}
        const auto end=UiClock::now();
        const auto us=std::chrono::duration_cast<std::chrono::microseconds>(end-start).count();
        if(perf.epoch!=generation.load() || !perf.count)perf={generation.load(),now};
        ++perf.count;perf.total+=us;
        perf.peak=std::max<long long>(perf.peak,us);
        perf.scan=std::max(perf.scan,scan_us);
        perf.host=std::max<long long>(perf.host,std::chrono::duration_cast<std::chrono::microseconds>(end-rust).count());
        if(us>16000 || now-perf.start>=std::chrono::seconds(5)){
            Diag::event(us>16000?1:3,"perf","ticks={} avg_us={} peak_us={} scan_peak_us={} host_peak_us={} ui_queue={} reserved={}",
                perf.count,perf.total/perf.count,perf.peak,perf.scan,perf.host,ui_queue.size(),reserved.size());
            perf={};
        }
    } catch (...) { log("[scene] world tick failed\n"); }
}

void start_world_timer() {
    static std::jthread timer([](std::stop_token stop) {
        while (!stop.stop_requested()) {
            std::this_thread::sleep_for(std::chrono::milliseconds(200));
            Diag::flush(journal);
            if (stop.stop_requested() || tick_queued.exchange(true)) continue;
            try {
                const auto epoch = generation.load();
                SKSE::GetTaskInterface()->AddTask([epoch] {
                    if (epoch == generation.load()) tick_world();
                    tick_queued.store(false);
                });
            } catch (...) { tick_queued.store(false); }
        }
    });
}

struct DialogueInput final : RE::BSTEventSink<RE::InputEvent*> {
    RE::BSEventNotifyControl ProcessEvent(RE::InputEvent* const* events, RE::BSTEventSource<RE::InputEvent*>*) override {
        const auto token = dialogue_token.load();
        if (!events || !token) return RE::BSEventNotifyControl::kContinue;
        for (auto* event = *events; event; event = event->next) {
            const auto* key = event->AsButtonEvent();
            // DirectInput DIK_RETURN. Observe it without suppressing other inputs.
            if (!key || key->GetDevice() != RE::INPUT_DEVICE::kKeyboard || key->GetIDCode() != 0x1C || !key->IsDown()) continue;
            try {
                SKSE::GetTaskInterface()->AddTask([token] {
                    auto* ui = RE::UI::GetSingleton();
                    if (token == dialogue_token.load() && ui && !ui->GameIsPaused() && !api->IsUIModeActive())
                        finish_active_ui(true, "[scene] dialogue completed by input\n");
                });
            } catch (...) { log("[scene] could not queue dialogue key\n"); }
            break;
        }
        return RE::BSEventNotifyControl::kContinue;
    }
} dialogue_input;

void on_scene_page(ViewId source, const char* argument, void*) noexcept {
    try {
        if (!argument) return;
        auto size = strnlen_s(argument, 4097);
        if (size > 4096) return;
        auto epoch = generation.load();
        SKSE::GetTaskInterface()->AddTask([source, epoch, reply = std::string(argument, size)] {
            if (source != scene_view || epoch != generation.load() || !choice_presented ||
                !active_ui || active_ui->command != 1) return;
            char* raw{};
            const auto operation=active_ui->operation;
            const auto code=ntr_bridge_v1(state, 8, reinterpret_cast<const uint8_t*>(reply.data()), reply.size(), &raw);
            Diag::event(code?1:3,"ui.reply","op={} code={}",operation,code);
            if (code == 0)
                clear_active_ui();
            ntr_string_free_v1(raw);
        });
    } catch (...) { log("[scene] could not queue reply\n"); }
}

struct NoteActivation final : RE::BSTEventSink<RE::TESActivateEvent> {
    RE::BSEventNotifyControl ProcessEvent(const RE::TESActivateEvent* event,
            RE::BSTEventSource<RE::TESActivateEvent>*) override {
        if (!event || !event->objectActivated || event->actionRef.get() != RE::PlayerCharacter::GetSingleton() ||
            !event->objectActivated->IsDynamicForm()) return RE::BSEventNotifyControl::kContinue;
        try {
            auto id = event->objectActivated->GetFormID();
            auto epoch = generation.load();
            SKSE::GetTaskInterface()->AddTask([id, epoch] {
                if (epoch != generation.load() || !note_view || !in_game || !current_note.empty()) return;
                char* raw{};
                ntr_bridge_v1(state, 7, reinterpret_cast<const uint8_t*>(&id), sizeof(id), &raw);
                RustString payload{raw, &ntr_string_free_v1};
                if (!payload || api->RequestUIMode(note_view, 0) != Result::Ok) return;
                current_note = payload.get();
                api->InteropCall(note_view, "ntrNoteState", current_note.c_str());
            });
        } catch (...) { log("NTRFramework: note activation failed\n"); }
        return RE::BSEventNotifyControl::kContinue;
    }
} note_activation;

void on_note_page(ViewId source, const char* argument, void*) noexcept {
    if (!argument || strnlen_s(argument,65)>64 ||
        (std::strcmp(argument,"close")!=0 && !std::string_view(argument).starts_with("read-")))return;
    try {
        const auto epoch = generation.load();
        SKSE::GetTaskInterface()->AddTask([source, epoch,action=std::string(argument)] {
            if (epoch != generation.load() || source != note_view || current_note.empty()) return;
            if(action!="close" && api->GetUIModeOwner()==mod){
                char* raw{};
                if(ntr_bridge_v1(state,17,reinterpret_cast<const uint8_t*>(action.data()),action.size(),&raw))
                    log("[scene] stale note receipt rejected\n");
                ntr_string_free_v1(raw);
            }
            if (api->GetUIModeOwner() == mod) api->ReleaseUIMode(mod);
            api->ShowView(note_view, false);
            current_note.clear();
        });
    } catch (...) { log("NTRFramework: could not close note view\n"); }
}

void publish() {
    if(save_warning || save_blocked)RE::DebugNotification("NTR Framework: co-save error. Preserve the previous save.");
    char* raw{};
    ntr_bridge_v1(state, 4, nullptr, 0, &raw);
    if (raw) {
        if (view) api->InteropCall(view, channel, raw);
        ntr_string_free_v1(raw);
    }
}

void on_page(ViewId source, const char* argument, void*) noexcept {
    try {
        if (!argument) return;
        const auto length = strnlen_s(argument, limit + 1);
        if (length > limit) return;
        const auto epoch = generation.load();
        SKSE::GetTaskInterface()->AddTask([source, epoch, request = std::string(argument, length)] {
            if (source != view || epoch != generation.load()) return;
            char* raw{};
            const auto code = ntr_bridge_v1(state, 0, reinterpret_cast<const uint8_t*>(request.data()), request.size(), &raw);
            Diag::event(code<0?1:3,"ui.settings","request_bytes={} code={}",request.size(),code);
            RustString output{raw, &ntr_string_free_v1};
            if (code == 2 && output) {
                if (note_view && api->GetUIModeOwner() == mod &&
                    api->RequestUIMode(note_view, 0) == Result::Ok) {
                    current_note = output.get();
                    api->InteropCall(note_view, "ntrNoteState", current_note.c_str());
                } else {
                    log("[scene] could not open archived note view\n");
                    publish();
                }
                return;
            }
            if (output) api->InteropCall(view, channel, output.get());
            if (code == 1) {
                api->ReleaseUIMode(mod);
                api->ShowView(view, false);
            }
        });
    } catch (...) { log("NTRFramework: page request could not be queued\n"); }
}

void on_event(const EventData* event, void*) noexcept {
    if (!event) return;
    if(event->type==Event::ViewDestroyed && event->view==monitor_view){monitor_view=0;monitor_visible=false;}
    if(event->type==Event::RenderDead)Diag::write(1,"ui","Magelight renderer stopped");
    if (event->type == Event::RenderDead) {
        settings_failed = choice_failed = dialogue_failed = true;
        current_note.clear();
        if (active_ui) finish_active_ui(false, "[scene] Magelight renderer unavailable\n");
        choice_mode = ChoiceMode::idle;
    }
    if (dialogue_view && event->view == dialogue_view) {
        if (event->type == Event::ViewDomReady) {
            dialogue_dom_ready = true;
            dialogue_failed = false;
        } else if (event->type == Event::ViewLoadFailed || event->type == Event::ViewDestroyed) {
            dialogue_dom_ready = false;
            dialogue_failed = true;
            if (event->type == Event::ViewDestroyed) dialogue_view = 0;
            if (active_ui && active_ui->command == 11) finish_active_ui(false, "[scene] dialogue view load failed\n");
        }
    }
    if (view && event->view == view) {
        if(event->type==Event::UIModeEntered)Diag::write(2,"ui.settings","F8 opened");
        if(event->type==Event::UIModeExited)Diag::write(2,"ui.settings","closed");
        if (event->type == Event::ViewDomReady) settings_failed=false;
        if (event->type == Event::ViewLoadFailed || event->type == Event::ViewDestroyed) settings_failed=true;
        if (event->type == Event::ViewDomReady || event->type == Event::UIModeEntered) publish();
    }
    if (scene_view && event->view == scene_view) {
        const bool has_choice = active_ui && active_ui->command == 1;
        switch (event->type) {
        case Event::ViewDomReady:
            choice_dom_ready = true;
            choice_failed = false;
            present_choice();
            break;
        case Event::UIModeEntered:
            if (choice_mode == ChoiceMode::requested && has_choice) {
                choice_mode = ChoiceMode::entered;
                present_choice();
            } else if (choice_mode == ChoiceMode::canceling) {
                // Cancellation raced with host entry. Release the late grant,
                // but keep this view reserved until its exit event arrives.
                choice_mode = api->GetUIModeOwner() == mod && api->ReleaseUIMode(mod) == Result::Ok ?
                    ChoiceMode::closing : ChoiceMode::idle;
                api->ShowView(scene_view, false);
            }
            break;
        case Event::UIModeRefused:
            if (choice_mode == ChoiceMode::requested && has_choice) {
                choice_mode = ChoiceMode::idle;
                log("[scene] choice UI mode refused; will retry\n");
            } else if (choice_mode == ChoiceMode::canceling) {
                choice_mode = ChoiceMode::idle;
            }
            break;
        case Event::UIModeExited:
            choice_mode = ChoiceMode::idle;
            if (has_choice) finish_active_ui(true, "[scene] choice dismissed\n");
            break;
        case Event::ViewLoadFailed:
        case Event::ViewDestroyed:
            choice_failed = true;
            choice_dom_ready = false;
            if (has_choice) finish_active_ui(false, "[scene] choice view failed to load\n");
            if (event->type == Event::ViewDestroyed) {
                scene_view = 0;
                choice_mode = ChoiceMode::idle;
            }
            break;
        default: break;
        }
    }
    if (note_view && event->view == note_view) {
        if (event->type==Event::ViewLoadFailed || event->type==Event::ViewDestroyed) {
            const bool owned=!current_note.empty();
            current_note.clear();
            if(event->type==Event::ViewDestroyed)note_view=0;
            if(owned && api->GetUIModeOwner()==mod)api->ReleaseUIMode(mod);
            return;
        }
        if (event->type == Event::UIModeEntered && !current_note.empty()) {
            api->ShowView(view, false);
            api->InteropCall(note_view, "ntrNoteState", current_note.c_str());
        } else if (event->type == Event::ViewDomReady && !current_note.empty()) {
            api->InteropCall(note_view, "ntrNoteState", current_note.c_str());
        }
        if (event->type == Event::UIModeExited || event->type == Event::UIModeRefused) {
            api->ShowView(note_view, false);
            current_note.clear();
        }
    }
    if (event && event->type == Event::ViewLoadFailed) log("NTRFramework: Magelight view failed to load\n");
}

void setup_ui() {
    if (view) return;
    wchar_t exe[32768]{};
    auto length = GetModuleFileNameW(nullptr, exe, static_cast<DWORD>(std::size(exe)));
    if (!length || length == std::size(exe)) return;
    const auto data_path = std::filesystem::path(exe).parent_path() / L"Data";
    journal=data_path.parent_path()/L"NTRFramework.jsonl";
    const auto package_path = (data_path / L"SKSE/Plugins/NTRFrameworkPacks").u8string();
    scene_ready = state && ntr_scene_configure_v1(state, reinterpret_cast<const char*>(package_path.c_str()), scene_native) == 0;
    start_world_timer();
    if(!scene_ready)Diag::write(1,"host","scene configuration failed");
    api = RequestApi4();
    if (!api || api->apiVersion != 4 || api->hostVersionNumber < 10701) {
        api = nullptr;
        log("NTRFramework: Magelight 1.7.1+ API v4 unavailable\n");
        return;
    }
    const auto path = (data_path / L"Magelight/NTRFramework/index.html").u8string();
    ModDesc desc{};
    desc.size = sizeof(desc);
    desc.modId = "NTRFramework";
    desc.displayName = "NTR Framework";
    desc.minHostVersion = 10701;
    desc.callbackThread = CallbackThread::GameThread;
    desc.onEvent = on_event;
    if (api->RegisterMod(&desc, &mod) != Result::Ok) { log("NTRFramework: Magelight registration failed\n"); return; }
    ViewDesc page{};
    page.size = sizeof(page);
    page.name = "settings";
    page.htmlPath = reinterpret_cast<const char*>(path.c_str());
    page.fullscreen = true;
    page.layer = Layer::Panel;
    if (api->CreateViewEx(mod, &page, &view) != Result::Ok ||
        api->RegisterJSListenerEx(view, "ntrFrameworkSettingsAction", on_page, nullptr) != Result::Ok ||
        api->BindHotkey(view, 0x42, kHotkeyActionToggleUIMode) != Result::Ok) {
        api->UnregisterMod(mod);
        view = 0;
        mod = 0;
        log("NTRFramework: settings creation, listener or F8 binding failed\n");
        return;
    }
    std::error_code probe_error;
    if (!std::filesystem::exists(data_path / L"SKSE/Plugins/NTRFrameworkPacks/ntr.resource-probe",probe_error) && !probe_error)
        Diag::event(3,"probe.optional","not installed");
    else if (!state || ntr_probe_configure_v1(state, reinterpret_cast<const uint8_t*>(package_path.c_str()), package_path.size(), spawn_probe) != 0)
        log("NTRFramework: JSON resource probe package unavailable\n");
    if (auto* events = RE::ScriptEventSourceHolder::GetSingleton()) events->AddEventSink(&note_activation);
    ViewDesc note{};
    note.size = sizeof(note);
    note.name = "dynamic-note";
    auto note_path = (data_path / L"Magelight/NTRFramework/note.html").u8string();
    note.htmlPath = reinterpret_cast<const char*>(note_path.c_str());
    note.fullscreen = true;
    note.startVisible = false;
    note.layer = Layer::Popup;
    if (api->CreateViewEx(mod, &note, &note_view) == Result::Ok)
        api->RegisterJSListenerEx(note_view, "ntrNoteAction", on_note_page, nullptr);
    ViewDesc dialogue{};
    dialogue.size = sizeof(dialogue);
    dialogue.name = "dialogue-overlay";
    const auto dialogue_path = (data_path / L"Magelight/NTRFramework/dialogue.html").u8string();
    dialogue.htmlPath = reinterpret_cast<const char*>(dialogue_path.c_str());
    dialogue.fullscreen = true;
    dialogue.clickThrough = true;
    dialogue.layer = Layer::Hud;
    if (api->CreateViewEx(mod, &dialogue, &dialogue_view) != Result::Ok) {
        dialogue_view = 0;
        log("[scene] failed to create dialogue overlay\n");
    } else if (auto* input = RE::BSInputDeviceManager::GetSingleton()) {
        input->AddEventSink(&dialogue_input);
    }
    ViewDesc monitor{};
    monitor.size=sizeof(monitor);
    monitor.name="runtime-monitor";
    const auto monitor_path=(data_path / L"Magelight/NTRFramework/monitor.html").u8string();
    monitor.htmlPath=reinterpret_cast<const char*>(monitor_path.c_str());
    monitor.fullscreen=true;
    monitor.startVisible=false;
    monitor.clickThrough=true;
    monitor.layer=Layer::Hud;
    if(api->CreateViewEx(mod,&monitor,&monitor_view)!=Result::Ok){
        monitor_view=0;Diag::write(1,"ui","diagnostic overlay unavailable");
    }
    ViewDesc scene{};
    scene.size = sizeof(scene);
    scene.name = "scene-choice";
    auto scene_path = (data_path / L"Magelight/NTRFramework/scene.html").u8string();
    scene.htmlPath = reinterpret_cast<const char*>(scene_path.c_str());
    scene.fullscreen = true;
    scene.layer = Layer::Popup;
    if (api->CreateViewEx(mod, &scene, &scene_view) != Result::Ok ||
        api->RegisterJSListenerEx(scene_view, "ntrSceneAction", on_scene_page, nullptr) != Result::Ok) {
        scene_view = 0;
        log("[scene] choice UI unavailable; simulation suspended\n");
    }
    log("NTRFramework: native settings and resource probe views initialized (F8)\n");
}

void reset() {
    recovery.clear();
    Encounter::clear();
    for(auto id:reserved){
        auto* actor=RE::TESForm::LookupByID<RE::Actor>(id);
        release_direction(actor,id);
        if(actor&&directed_gaze.contains(id)&&actor->Is3DLoaded()){
            if(auto* process=actor->GetActorRuntimeData().currentProcess)process->ClearActionHeadtrackTarget(false);
        }
    }
    held_ai.clear();directed_idle.clear();drawn_weapon.clear();
    {std::lock_guard lock(quest_events.guard);quest_events.pending.clear();}
    directed_gaze.clear();reserved.clear();next_scan={};previous_cell=0;save_warning=false;
    save_blocked = false;
    ++generation;
    Diag::session=generation.load();
    Diag::configure(0);
    if(monitor_view && monitor_visible)api->ShowView(monitor_view,false);
    monitor_visible=false;
    in_game = false;
    TravelBridge::Reset();
    SexLabBridge::Reset();
    last_hours.reset();
    if (!ui_queue.empty() || active_ui) log("[scene] UI queue cleared for session reset\n");
    ui_queue.clear();
    clear_active_ui();
    current_note.clear();
    if (note_view) api->ShowView(note_view, false);
    char* ignored{};
    ntr_bridge_v1(state, 1, nullptr, 0, &ignored);
    if (view) {
        if (api->QueryCapability("uimodecancel") == 1) api->CancelUIModeRequest(mod);
        if (api->GetUIModeOwner() == mod) api->ReleaseUIMode(mod);
        api->ShowView(view, false);
    }
}
void revert(SKSE::SerializationInterface*) noexcept { reset(); }
void snapshot_failure(const char* message) noexcept {
    Diag::write(1,"save.error",message);
    save_warning=true;
    log(message);
    try {
        SKSE::GetTaskInterface()->AddTask([]{
            RE::DebugNotification("NTR Framework: incomplete co-save. Keep your previous save.");
        });
    } catch (...) {}
}
void save(SKSE::SerializationInterface* serial) noexcept {
    const auto start=UiClock::now();
    Diag::write(2,"save.begin","co-save");
    try {
        // A begin marker distinguishes a failed first write from a fresh installation.
        const uint32_t marker=0x3242544E;
        if(!serial->WriteRecord(marker,Snapshot::version,&marker,sizeof(marker)))return snapshot_failure("NTRFramework: co-save unavailable\n");
        if (save_blocked) return snapshot_failure("NTRFramework: refusing to overwrite invalid state\n");
        Snapshot::Streams data;
        constexpr std::array commands{2u,5u,9u};
        for (std::size_t i = 0; i < data.size(); ++i) {
            char* raw{};
            const auto status = ntr_bridge_v1(state, commands[i], nullptr, 0, &raw);
            RustString payload{raw, &ntr_string_free_v1};
            if (status || !payload) return snapshot_failure("NTRFramework: snapshot encoding failed\n");
            data[i] = payload.get();
        }
        if (data[2].size() >= 3 * 1024 * 1024) log("[save] scene data above 3 MiB; using chunked storage\n");
        const auto id = static_cast<uint64_t>(std::chrono::steady_clock::now().time_since_epoch().count());
        if (!save_direction(serial) || !Snapshot::write(data,id,[serial](uint32_t type,const void* p,uint32_t n){
            return serial->WriteRecord(type, Snapshot::version, p, n);
        })) snapshot_failure("NTRFramework: snapshot size or SKSE write failure\n");
        else {
            save_warning=false;
            Diag::event(2,"save.commit","snapshot={} settings={} probe={} scenes={} time_us={}",id,data[0].size(),data[1].size(),data[2].size(),
                std::chrono::duration_cast<std::chrono::microseconds>(UiClock::now()-start).count());
        }
    } catch (...) { snapshot_failure("NTRFramework: could not prepare snapshot\n"); }
}
void load(SKSE::SerializationInterface* serial) noexcept {
    const auto start=UiClock::now();
    auto reject = [] {
        reset();
        save_blocked = true;
        snapshot_failure("NTRFramework: invalid, unsupported or incomplete snapshot; simulation suspended\n");
    };
    try {
        Snapshot::Reader reader;
        bool legacy{}, modern{},begun{};
        uint32_t type{}, version{}, size{};
        while (serial->GetNextRecordInfo(type, version, size)) {
            if(type==direction_record){
                if(!begun||!recovery.empty()||version!=1||!size||size%sizeof(Direction)||size>1024*sizeof(Direction))return reject();
                recovery.resize(size/sizeof(Direction));
                if(serial->ReadRecordData(recovery.data(),size)!=size)return reject();
                for(auto& d:recovery){
                    if(!d.actor||!d.base||d.flags>127 ||
                        ((d.flags&Direction::confidence) && !(d.flags&Direction::fight)))return reject();
                    uint32_t actor{},base{};
                    if(!serial->ResolveFormID(d.actor,actor)||!serial->ResolveFormID(d.base,base))d.actor=0;
                    else {d.actor=actor;d.base=base;}
                }
                continue;
            }
            if(type==0x3242544E){
                uint32_t value{};
                if(begun||modern||legacy||version!=Snapshot::version||size!=sizeof(value)||serial->ReadRecordData(&value,size)!=size||value!=type)return reject();
                begun=true;
                continue;
            }
            const bool chunk = type == Snapshot::chunkType || type == Snapshot::commitType;
            const auto index = type == record ? 0u : type == resource_record ? 1u : 2u;
            if (!chunk && type != record && type != resource_record && type != scene_record) continue;
            if (!size || (chunk ? (legacy || version != Snapshot::version || size > Snapshot::block + sizeof(Snapshot::Header))
                                : (modern || version != 1 || size > Snapshot::limits[index]))) return reject();
            std::vector<uint8_t> bytes(size);
            if (serial->ReadRecordData(bytes.data(), size) != size) return reject();
            if (chunk) {
                modern = true;
                if (!reader.add(type, bytes.data(), size)) return reject();
            } else {
                legacy = true;
                if (!reader.data[index].empty()) return reject();
                reader.data[index].assign(reinterpret_cast<const char*>(bytes.data()), size);
            }
        }
        if ((begun||modern) && !reader.complete) return reject();
        constexpr std::array commands{3u,6u,10u};
        for (std::size_t i=0; i<commands.size(); ++i) {
            const auto& data = reader.data[i];
            if (data.empty()) continue;
            char* ignored{};
            if (ntr_bridge_v1(state,commands[i],reinterpret_cast<const uint8_t*>(data.data()),data.size(),&ignored)) return reject();
        }
        if (ntr_remap_v2(state, serial, [](void* context, uint32_t old) -> uint32_t {
            RE::FormID id{};
            return static_cast<SKSE::SerializationInterface*>(context)->ResolveFormID(old, id) ? id : 0;
        }) != 0) return reject();
        Diag::event(2,"load","snapshot={} legacy={} chunked={} settings={} probe={} scenes={} time_us={}",reader.generation,legacy,modern,
            reader.data[0].size(),reader.data[1].size(),reader.data[2].size(),std::chrono::duration_cast<std::chrono::microseconds>(UiClock::now()-start).count());
    } catch (...) { reject(); }
}
void message(SKSE::MessagingInterface::Message* event) noexcept {
    try {
        using M = SKSE::MessagingInterface;
        switch (event->type) {
        case M::kDataLoaded:
            if(auto* bus=SKSE::GetModCallbackEventSource())bus->AddEventSink(&quest_events);
            if(auto* events=RE::ScriptEventSourceHolder::GetSingleton()){
                events->AddEventSink<RE::TESSleepStopEvent>(&quest_events);
                events->AddEventSink<RE::TESWaitStopEvent>(&quest_events);
                events->AddEventSink<RE::TESHitEvent>(&Encounter::counter);
            }
            setup_ui(); break;
        case M::kPreLoadGame: reset(); break;
        case M::kPostLoadGame:
            if (save_blocked) break;
            if (!event->data) reset();
            else {
                in_game = true;
                const auto epoch = generation.load();
                SKSE::GetTaskInterface()->AddTask([epoch] {
                    if (!in_game || epoch != generation.load()) return;
                    if(!recovery.empty())restore_direction();
                    char* raw{};
                    ntr_bridge_v1(state, 11, nullptr, 0, &raw);
                    ntr_string_free_v1(raw);
                    tick_world();
                });
            }
            publish(); break;
        case M::kNewGame: reset(); in_game = true; publish(); break;
        default: break;
        }
    } catch (...) { log("NTRFramework: lifecycle callback failed\n"); }
}
}

namespace TravelBridge { void diagnostic(const char* line){Diag::write(std::string_view(line).contains("activated")?2:1,"travel",line);} }
extern "C" __declspec(dllexport) constinit const SKSE::PluginVersionData SKSEPlugin_Version = plugin_info;

extern "C" __declspec(dllexport) bool SKSEPlugin_Query(const SKSE::QueryInterface* skse, SKSE::PluginInfo* info) {
    if (!skse || !info) return false;
    info->infoVersion = SKSE::PluginInfo::kVersion;
    info->name = plugin_info.pluginName;
    info->version = plugin_info.pluginVersion;
    return supported_runtime(skse);
}

extern "C" __declspec(dllexport) bool SKSEPlugin_Load(const SKSE::LoadInterface* skse) {
    if (!supported_runtime(skse)) return false;
    SKSE::Init(skse);
    const auto* serial = SKSE::GetSerializationInterface();
    const auto* messaging = SKSE::GetMessagingInterface();
    if (!serial || !messaging || !SKSE::GetTaskInterface()) return false;
    state = ntr_create_v1();
    if (!state) return false;
    if (!messaging->RegisterListener(message)) { ntr_destroy_v1(state); state = nullptr; return false; }
    serial->SetUniqueID(record);
    serial->SetRevertCallback(revert);
    serial->SetSaveCallback(save);
    serial->SetLoadCallback(load);
    if (!TravelBridge::Register()) log("[travel] Papyrus integration unavailable\n");
    if(auto* papyrus=SKSE::GetPapyrusInterface())papyrus->Register(Encounter::bind);
    if (!SexLabBridge::Register()) log("[sexlab] Papyrus integration unavailable\n");
    return true;
}
