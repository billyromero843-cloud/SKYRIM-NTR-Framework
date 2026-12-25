#include "travel_bridge.h"
#include "route_progress.h"
#include "ntr_framework.h"
#include "sexlab_bridge.h"
#include "diagnostics.h"
#include <RE/Skyrim.h>
#include <SKSE/SKSE.h>
#include <array>
#include <atomic>
#include <charconv>
#include <chrono>
#include <cmath>
#include <format>
#include <memory>
#include <string>

namespace TravelBridge {
void diagnostic(const char*);
namespace {
using Clock = std::chrono::steady_clock;
constexpr auto script = "NTRTravelBridge";
constexpr auto quest_id = 0xD61;
struct AliasPair { std::int32_t actor, target; };
constexpr std::array<AliasPair, 2> alias_pairs{{{1, 0}, {2, 3}}};
constexpr auto sample_interval = std::chrono::seconds(2);
Clock::time_point last_tick{};
struct Slot {
    RouteProgress progress;
    Clock::time_point began{},sent{},telemetry{};
    std::int32_t logged_ack{};
    std::string operation;
    RE::FormID actor{}, target{};
    double radius{}, z{};
    Clock::time_point deadline{}, next_sample{}, last_progress{}, cleanup_retry{};
    RE::NiPoint3 position{};
    RE::NiPoint3 origin{};
    RE::FormID origin_cell{};
    float displacement{};
    bool crossed{};
    RE::TESObjectCELL* cell{};
    bool sampled{}, isolated{};
    bool tried_door{};
    unsigned retries{}, clears{};
    unsigned detours{};
    bool prolonged_conflict{};
    Clock::time_point conflict_since{};
    const char* result{};
};
std::array<Slot, 2> slots;
std::array<std::atomic_int32_t, 2> tokens{};
std::array<std::atomic_int32_t, 2> acknowledgements{};
std::int32_t serial = 0;
std::atomic_bool bound{};
bool cleanup_pending = true;

RE::TESQuest* quest() {
    auto* data = RE::TESDataHandler::GetSingleton();
    return data ? data->LookupForm<RE::TESQuest>(quest_id, "NTRFramework.esp") : nullptr;
}
RE::BGSRefAlias* alias(RE::TESQuest* q, std::uint32_t id) {
    if (!q) return nullptr;
    for (auto* value : q->aliases) {
        if (value && value->aliasID == id) return skyrim_cast<RE::BGSRefAlias*>(value);
    }
    return nullptr;
}
RE::TESObjectREFR* reference(RE::TESQuest* q, std::uint32_t id) {
    auto* a = alias(q, id);
    return a ? a->GetReference() : nullptr;
}
bool allowed(RE::StaticFunctionTag*, std::int32_t slot, std::int32_t token) {
    return slot >= 0 && slot < 2 && token != 0 && tokens[slot].load() == token;
}
void acknowledge(RE::StaticFunctionTag* tag, std::int32_t slot, std::int32_t token) {
    if (allowed(tag, slot, token)) acknowledgements[slot].store(token);
}
bool bind(RE::BSScript::IVirtualMachine* machine) {
    machine->RegisterFunction("Allowed", script, allowed);
    machine->RegisterFunction("Acknowledge", script, acknowledge);
    bound = true;
    return true;
}
bool dispatch(const char* method, RE::TESQuest* q, std::size_t i, RE::Actor* actor, RE::TESObjectREFR* target) {
    auto* vm = RE::SkyrimVM::GetSingleton();
    auto* machine = vm ? vm->impl.get() : nullptr;
    if (!machine || !bound || serial == INT32_MAX) return false;
    const auto token = ++serial;
    acknowledgements[i].store(0);
    tokens[i].store(token);
    auto args = std::unique_ptr<RE::BSScript::IFunctionArguments>(RE::MakeFunctionArguments(
        static_cast<RE::TESQuest*>(q), static_cast<std::int32_t>(i), std::int32_t(token),
        std::int32_t(alias_pairs[i].actor), std::int32_t(alias_pairs[i].target),
        static_cast<RE::Actor*>(actor), static_cast<RE::TESObjectREFR*>(target)));
    RE::BSTSmartPointer<RE::BSScript::IStackCallbackFunctor> result;
    slots[i].sent=Clock::now();
    const auto accepted=machine->DispatchStaticCall(script, method, args.get(), result);
    Diag::event(accepted?2:1,"papyrus.send","method={} slot={} token={} actorAlias={} targetAlias={} accepted={}",method,i,token,alias_pairs[i].actor,alias_pairs[i].target,accepted);
    if(accepted)return true;
    tokens[i].store(0);
    return false;
}
bool options(std::string_view text, std::array<double, 3>& values) {
    for (std::size_t i = 0; i < values.size(); ++i) {
        const auto sep = text.find(':');
        if ((sep == text.npos) != (i == values.size() - 1)) return false;
        const auto value = text.substr(0, sep);
        if (value.empty()) return false;
        const auto end = value.data() + value.size();
        const auto parsed = std::from_chars(value.data(), end, values[i]);
        if (parsed.ec != std::errc{} || parsed.ptr != end || !std::isfinite(values[i])) return false;
        if (sep != text.npos) text.remove_prefix(sep + 1);
    }
    return values[0] >= 1 && values[0] <= 4096 && values[1] >= 1 && values[1] <= 120 && values[2] >= 1 && values[2] <= 1800;
}
bool live(const RE::TESObjectREFR* ref) {
    return ref && !ref->IsDisabled() && !ref->IsDeleted() && !ref->IsMarkedForDeletion();
}
void report(NtrHandle* handle, const std::string& operation, const char* status, const Slot* stats=nullptr) {
    if (operation.empty()) return;
    const auto displacement=stats?stats->displacement:0.f;
    const auto crossed=stats&&stats->crossed;
    const auto ms=stats?std::chrono::duration_cast<std::chrono::milliseconds>(Clock::now()-stats->began).count():0;
    Diag::event(std::string_view(status)=="completed"?2:1,"travel.end","op={} result={} displacement={:.1f} crossed={} elapsed_ms={} retries={}",operation,status,displacement,crossed,ms,stats?stats->retries:0);
    const auto json = std::format("{{\"operation\":\"{}\",\"status\":\"{}\",\"displacement\":{:.1f},\"crossed\":{},\"elapsed_ms\":{},\"retries\":{},\"detours\":{},\"conflict\":{}}}",operation,status,displacement,crossed,ms,stats?stats->retries:0,stats?stats->detours:0,stats&&stats->prolonged_conflict);
    char* output{};
    ntr_bridge_v1(handle, 16, reinterpret_cast<const std::uint8_t*>(json.data()), json.size(), &output);
    ntr_string_free_v1(output);
}
void finish(Slot& slot, std::size_t i, const char* status) {
    Diag::event(2,"travel.cleanup","op={} slot={} outcome={} actor={:08X}",slot.operation,i,status,slot.actor);
    tokens[i].store(0);
    slot.result = status;
    slot.cleanup_retry = {};
}
// Only assist a stalled actor already at a direct, public door. Never force
// teleportation, unlock a door or activate anything while enumerating a cell.
bool try_door(RE::Actor& actor, RE::TESObjectCELL* destination) {
    auto* cell=actor.GetParentCell();
    if(!cell || !destination || cell==destination || !cell->IsAttached())return false;
    RE::ObjectRefHandle door;
    float closest=135.f;
    cell->ForEachReferenceInRange(actor.GetPosition(),closest,[&](RE::TESObjectREFR* r){
        if(live(r) && r->GetBaseObject() && r->GetBaseObject()->Is(RE::FormType::Door)){
            auto* extra=r->extraList.GetByType<RE::ExtraTeleport>();
            if(extra && extra->teleportData){
                auto linked=extra->teleportData->linkedDoor.get();
                auto distance=r->GetPosition().GetDistance(actor.GetPosition());
                if(live(linked.get()) && linked->GetParentCell()==destination && distance<closest){
                    closest=distance;door=r->GetHandle();
                }
            }
        }
        return RE::BSContainer::ForEachResult::kContinue;
    });
    auto r=door.get();
    if(!live(r.get())||r->IsLocked()||r->IsActivationBlocked()||r->IsOffLimits())return false;
    return r->ActivateRef(&actor,0,nullptr,1,false);
}
}

bool Register() {
    const auto* papyrus = SKSE::GetPapyrusInterface();
    return papyrus && papyrus->Register(bind);
}
bool Available() {
    auto* q = quest();
    if (!q || !q->IsRunning() || !bound || cleanup_pending) return false;
    for (std::uint32_t i = 0; i < 4; ++i) {
        const auto* entry = alias(q, i);
        if (!entry || !entry->flags.any(RE::BGSBaseAlias::FLAGS::kOptional)) return false;
    }
    bool free=false;
    for (const auto& slot : slots) if (!slot.result && slot.operation.empty()) free=true;
    if(!free) return false;
    auto* vm = RE::SkyrimVM::GetSingleton();
    RE::BSTSmartPointer<RE::BSScript::ObjectTypeInfo> type;
    return vm && vm->impl && vm->impl->GetScriptObjectType(script, type);
}
bool ControlsActor(std::uint32_t actor) {
    if (!actor) return false;
    for (const auto& s : slots) if (s.actor == actor) return true;
    auto* q=quest();
    if(q && q->IsRunning()) for(const auto& pair:alias_pairs) {
        auto* r=reference(q,pair.actor);
        if(r && r->GetFormID()==actor) return true;
    }
    return false;
}
bool Request(std::uint32_t actor, std::uint32_t target, std::string_view operation, std::string_view params) {
    auto reject=[&](const char* reason){
        Diag::event(1,"travel.reject","op={} actor={:08X} target={:08X} reason={}",operation,actor,target,reason);
        return false;
    };
    if (!Available()) return reject("bridge unavailable or slots full");
    if (operation.empty() || operation.size() > 96 || operation.find_first_not_of("abcdefghijklmnopqrstuvwxyz0123456789-") != operation.npos) return reject("invalid operation");
    std::array<double, 3> values{};
    if (!options(params, values)) return reject("invalid travel options");
    auto* source = RE::TESForm::LookupByID<RE::Actor>(actor);
    auto* destination = RE::TESForm::LookupByID<RE::TESObjectREFR>(target);
    if (!live(source)) return reject("actor unavailable");
    if (!live(destination)) return reject("target unavailable");
    if (source == destination || source == RE::PlayerCharacter::GetSingleton()) return reject("self or player");
    if (source->IsDead(false)) return reject("dead");
    if (source->IsInCombat()) return reject("combat");
    if (source->GetCurrentScene()) return reject("scene");
    if (SexLabBridge::ControlsActor(actor)) return reject("sexlab");
    if (ControlsActor(actor)) return reject("actor already controlled");
    for (const auto& slot : slots) if (!slot.operation.empty() && (slot.actor == actor || slot.operation == operation)) return reject("duplicate");
    auto* q = quest();
    for (std::size_t i = 0; i < slots.size(); ++i) {
        auto& slot = slots[i];
        if (slot.result || !slot.operation.empty() || reference(q, static_cast<std::uint32_t>(alias_pairs[i].actor)) || reference(q, static_cast<std::uint32_t>(alias_pairs[i].target))) continue;
        if (!dispatch("Assign", q, i, source, destination)) return reject("Assign dispatch");
        Diag::event(2,"travel.request","op={} slot={} token={} actor={:08X} target={:08X} options={}",operation,i,tokens[i].load(),actor,target,params);
        slot.operation = operation;
        slot.began=Clock::now();
        slot.actor = actor;
        slot.origin=source->GetPosition();
        slot.origin_cell=source->GetParentCell()?source->GetParentCell()->GetFormID():0;
        slot.target = target;
        slot.radius = values[0];
        slot.z = values[1];
        slot.deadline = Clock::now() + std::chrono::duration_cast<Clock::duration>(std::chrono::duration<double>(values[2]));
        return true;
    }
    return reject("aliases occupied");
}
bool Stop(std::string_view operation) {
    for (std::size_t i = 0; i < slots.size(); ++i) {
        if (!operation.empty() && slots[i].operation == operation) {
            if (!slots[i].result) finish(slots[i], i, "stopped");
            return true;
        }
    }
    return false;
}
void Reset() {
    last_tick={};
    for (std::size_t i = 0; i < slots.size(); ++i) {
        tokens[i].store(0);
        acknowledgements[i].store(0);
        slots[i] = {};
    }
    cleanup_pending = true;
}
void Tick(NtrHandle* handle, bool playing) {
    const auto now=Clock::now();
    static bool paused=false;
    if ((!playing || paused) && last_tick!=Clock::time_point{}) {
        for(auto& s:slots) for(auto* t:{&s.deadline,&s.last_progress,&s.next_sample,&s.cleanup_retry,&s.conflict_since,&s.began,&s.sent})
            if(*t!=Clock::time_point{}) *t+=now-last_tick;
    }
    paused=!playing;
    last_tick=now;
    if(!playing) return;
    auto* q = quest();
    static int prior=-1;
    static uint64_t prior_session{};
    int health=!q?0:!q->IsRunning()?1:!bound?2:3;
    if(health==3){
        for(unsigned i=0;i<4;++i){
            const auto* a=alias(q,i);
            if(!a || !a->flags.any(RE::BGSBaseAlias::FLAGS::kOptional))health=4;
        }
    }
    static unsigned prior_level{};
    static bool prior_hud{};
    if(health!=prior || prior_session!=Diag::session.load() || prior_level!=Diag::level.load() || prior_hud!=Diag::hud.load()){
        prior_level=Diag::level.load();prior_hud=Diag::hud.load();
        prior=health;prior_session=Diag::session.load();
        auto* data=RE::TESDataHandler::GetSingleton();
        auto* pa=data?data->LookupForm<RE::TESPackage>(0xD62,"NTRFramework.esp"):nullptr;
        auto* pb=data?data->LookupForm<RE::TESPackage>(0xD63,"NTRFramework.esp"):nullptr;
        constexpr const char* reasons[]{"ESP or quest missing","quest stopped","Papyrus not bound","running","invalid aliases"};
        Diag::event(health==3 && pa && pb?2:1,"esp","TravelQuest={:08X} state={} A={:08X} B={:08X}",q?q->GetFormID():0,reasons[health],pa?pa->GetFormID():0,pb?pb->GetFormID():0);
    }
    if (!q || !q->IsRunning() || !bound) {
        for(auto& s:slots) if(!s.operation.empty()){report(handle,s.operation,"failed");s.operation.clear();}
        cleanup_pending=true;
        return;
    }
    if (cleanup_pending) {
        for (std::size_t i = 0; i < slots.size(); ++i) {
            slots[i]={};
            if(reference(q,alias_pairs[i].actor)||reference(q,alias_pairs[i].target))finish(slots[i],i,"stopped");
        }
        cleanup_pending = false;
    }
    for (std::size_t i = 0; i < slots.size(); ++i) {
        auto& slot = slots[i];
        auto* actor_ref = reference(q, static_cast<std::uint32_t>(alias_pairs[i].actor));
        auto* target = reference(q, static_cast<std::uint32_t>(alias_pairs[i].target));
        const auto ack=acknowledgements[i].load();
        if(ack && ack==tokens[i].load() && slot.logged_ack!=ack){
            slot.logged_ack=ack;
            Diag::event(2,"papyrus.ack","op={} slot={} token={} observed_ms={} actor={:08X} target={:08X}",slot.operation,i,ack,
                std::chrono::duration_cast<std::chrono::milliseconds>(now-slot.sent).count(),actor_ref?actor_ref->GetFormID():0,target?target->GetFormID():0);
        }
        if (slot.result) {
            if(slot.isolated){
                if(!actor_ref && !target){tokens[i].store(0);slot={};}
                continue;
            }
            const auto token = tokens[i].load();
            if (token && acknowledgements[i].load() == token && !actor_ref && !target) {
                report(handle, slot.operation, slot.result,&slot);
                tokens[i].store(0);
                slot = {};
            } else if (now >= slot.cleanup_retry) {
                if(++slot.clears>5){
                    slot.isolated=true;
                    report(handle,slot.operation,"failed");
                    slot.operation.clear();
                    diagnostic("[travel] alias cleanup isolated");
                    continue;
                }
                auto* previous = slot.actor ? RE::TESForm::LookupByID<RE::Actor>(slot.actor) : nullptr;
                dispatch("ClearSlot", q, i, previous, nullptr);
                slot.cleanup_retry = now + std::chrono::seconds(5);
            }
            continue;
        }
        if (slot.operation.empty()) continue;
        if (now >= slot.deadline) {
            Diag::event(1,"travel.timeout","op={} slot={} token={} ack={} actor={:08X} target={:08X}",slot.operation,i,tokens[i].load(),ack,actor_ref?actor_ref->GetFormID():0,target?target->GetFormID():0);
            finish(slot, i, "timeout"); continue;
        }
        const auto token = tokens[i].load();
        if (token && acknowledgements[i].load() != token) continue;
        auto* actor = actor_ref ? actor_ref->As<RE::Actor>() : nullptr;
        if (!live(actor) || !live(target) || actor->GetFormID() != slot.actor || target->GetFormID() != slot.target || actor->IsDead(false)) {
            Diag::event(1,"travel.alias","op={} slot={} actor={:08X}/{:08X} target={:08X}/{:08X} invalid, dead or mismatched",slot.operation,i,actor?actor->GetFormID():0,slot.actor,target?target->GetFormID():0,slot.target);
            finish(slot, i, "failed");
            continue;
        }
        if(actor->IsInCombat() || actor->GetCurrentScene() || SexLabBridge::ControlsActor(slot.actor)){
            Diag::event(2,"travel.interrupt","op={} reason={}",slot.operation,actor->IsInCombat()?"combat":actor->GetCurrentScene()?"scene":"sexlab");
            finish(slot,i,"stopped");continue;
        }
        const auto p = actor->GetPosition();
        auto* cell = actor->GetParentCell();
        const auto delta = p - target->GetPosition();
        if(cell && slot.origin_cell){
            if(cell->GetFormID()!=slot.origin_cell)slot.crossed=true;
            else{
                const auto moved=std::hypot(p.x-slot.origin.x,p.y-slot.origin.y);
                if(std::isfinite(moved)&&moved>slot.displacement)slot.displacement=moved;
            }
        }
        if(Diag::level>=2 && now>=slot.telemetry){
            slot.telemetry=now+std::chrono::milliseconds(Diag::level>=3?500:2000);
            auto* current=actor->Is3DLoaded()?actor->GetCurrentPackage():nullptr;
            auto* file=current?current->GetFile():nullptr;
            auto* edid=current?current->GetFormEditorID():nullptr;
            auto* dest=target->GetParentCell();
            auto* name=actor->GetDisplayFullName();
            const bool same=cell && dest==cell;
            Diag::event(2,"travel.sample","op={} slot={} actor={:08X} name={} cell={:08X} target={:08X} dest={:08X} distance={:.1f} dz={:.1f} elapsed={:.1f} loaded={} expected=NTRFramework.esp:{:06X} actual={:08X} {} {} retries={}",
                slot.operation,i,slot.actor,name?name:"?",cell?cell->GetFormID():0,slot.target,dest?dest->GetFormID():0,
                same?std::hypot(delta.x,delta.y):-1.f,same?std::abs(delta.z):-1.f,std::chrono::duration<double>(now-slot.began).count(),
                actor->Is3DLoaded(),0xD62+i,current?current->GetFormID():0,edid?edid:"",file?file->GetFilename():std::string_view{},slot.retries);
        }
        if (cell && cell == target->GetParentCell() && std::abs(delta.z) < slot.z && std::hypot(delta.x, delta.y) <= slot.radius) {
            finish(slot, i, "completed");
            continue;
        }
        if (!actor->Is3DLoaded()) { slot.sampled = false; slot.conflict_since={};slot.progress={};continue; }
        if (now < slot.next_sample) continue;
        slot.next_sample = now + sample_interval;
        auto* actual=actor->GetCurrentPackage();
        auto* expected=RE::TESDataHandler::GetSingleton()->LookupForm<RE::TESPackage>(0xD62+static_cast<unsigned>(i),"NTRFramework.esp");
        if(!expected){finish(slot,i,"failed");continue;}
        const bool conflict=actual!=expected;
        if(conflict){
            if(slot.conflict_since==Clock::time_point{}) slot.conflict_since=now;
            if(now-slot.conflict_since>=std::chrono::seconds(5))slot.prolonged_conflict=true;
        }else slot.conflict_since={};
        const auto stall=cell==target->GetParentCell()?std::chrono::seconds(16):std::chrono::seconds(30);
        const bool fixedExit=slot.operation.starts_with("visit-exit-") && cell &&
            cell==target->GetParentCell() && !conflict;
        if(!fixedExit || cell!=slot.cell) slot.progress={};
        const bool detour=fixedExit && slot.progress.stalled(
            std::chrono::duration<double>(now-slot.began).count(),std::hypot(delta.x,delta.y));
        if(detour) {
            ++slot.detours;
            Diag::event(1,"travel.detour","op={} best={:.1f} distance={:.1f}",slot.operation,slot.progress.best,std::hypot(delta.x,delta.y));
        }
        if(detour || (conflict && now-slot.conflict_since>=std::chrono::seconds(10)) ||
           (slot.sampled && cell==slot.cell && p.GetDistance(slot.position)<15.f && now-slot.last_progress>=stall)){
            const auto line=std::format("[travel] actor={:08X} cell={:08X} package={:08X} expected={:08X} retries={}",
                slot.actor,cell?cell->GetFormID():0,actual?actual->GetFormID():0,expected->GetFormID(),slot.retries);
            Diag::event(1,conflict?"travel.conflict":"travel.stall","op={} {} owner={}",slot.operation,line,
                actual && actual->GetFile()?actual->GetFile()->GetFilename():std::string_view{});
            if(slot.retries>=2 || (detour && slot.retries>=1)){finish(slot,i,conflict?"failed":"stuck");continue;}
            ++slot.retries;
            if(!conflict && !slot.tried_door && try_door(*actor,target->GetParentCell())){
                slot.tried_door=true;
                diagnostic("[travel] activated direct door to target cell");
            }else actor->EvaluatePackage(true,false);
            slot.conflict_since={};slot.sampled=false;slot.progress={};
            continue;
        }
        if (!slot.sampled || cell != slot.cell || p.GetDistance(slot.position) >= 15.0F) {
            slot.sampled = true;
            slot.cell = cell;
            slot.position = p;
            slot.last_progress = now;
        }
    }
}
}
