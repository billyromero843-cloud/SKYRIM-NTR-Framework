#include <RE/Skyrim.h>
#include <SKSE/SKSE.h>

#include "sexlab_bridge.h"
#include "travel_bridge.h"
#include "diagnostics.h"
#include "ntr_framework.h"

#include <algorithm>
#include <atomic>
#include <charconv>
#include <chrono>
#include <format>
#include <memory>
#include <mutex>
#include <optional>
#include <random>
#include <string>
#include <vector>
#include <unordered_map>

namespace SexLabBridge {
namespace {
using Clock = std::chrono::steady_clock;
using VM = RE::BSScript::IVirtualMachine;
constexpr auto script = "NTRSexLabBridge";
constexpr auto start_timeout = std::chrono::seconds(60);
constexpr auto run_timeout = std::chrono::minutes(30);
constexpr auto stop_timeout = std::chrono::seconds(30);
constexpr auto probe_interval = std::chrono::seconds(10);
// The stock callback proves playback ended, not why it ended.

struct Operation {
    std::string id;
    std::string hook;
    std::uint64_t epoch;
    Clock::time_point deadline;
    std::vector<RE::FormID> actors;
    RE::FormID sender{};
    int thread{-1};
    bool start_accepted{};
    bool start_failed{};
    bool saw_start{};
    bool saw_end{};
    bool reported_running{};
    bool stop_requested{};
    bool stop_called{};
    std::optional<bool> stop_confirmed;
    bool released{};
    Clock::time_point check_after{};
};

// Papyrus native functions and ModCallbackEvent can run outside the game thread.
// Only Tick calls Rust; never hold this lock across VM dispatch or Rust calls.
std::mutex mutex;
std::optional<Operation> active;
struct Check {std::string ticket;Clock::time_point expires;bool free{};};
std::unordered_map<RE::FormID,Check> checks;
std::uint64_t epoch = 1;
std::uint64_t serial = 0;
std::string probe_ticket;
Clock::time_point next_probe{};
std::optional<bool> probe_ready;
std::atomic_bool bound{};
bool registered{};

std::string ticket() {
    static const auto nonce = [] {
        std::random_device random;
        return (static_cast<std::uint64_t>(random()) << 32) | random();
    }();
    return std::format("NTRSL{:016x}X{:x}X{:x}", nonce, epoch, ++serial);
}

Operation* owned(std::string_view hook) {
    return active && active->epoch == epoch && active->hook == hook ? &*active : nullptr;
}

void on_probe(RE::StaticFunctionTag*, RE::BSFixedString key, bool ready) {
    const std::lock_guard lock(mutex);
    if (probe_ticket.empty() || probe_ticket != std::string_view(key)) return;
    probe_ticket.clear();
    if(probe_ready!=ready)Diag::event(2,"sexlab.probe","ready={}",ready);
    probe_ready = ready;
}

bool can_prepare(RE::StaticFunctionTag*, RE::BSFixedString hook) {
    const std::lock_guard lock(mutex);
    const auto* op = owned(hook);
    return op && !op->stop_requested && !op->start_failed && Clock::now() < op->deadline;
}

bool bind_owned(RE::StaticFunctionTag*, RE::BSFixedString hook, int thread, RE::TESQuest* sender) {
    if (!sender || thread < 0) return false;
    const std::lock_guard lock(mutex);
    auto* op = owned(hook);
    if (!op || op->sender || op->stop_requested || Clock::now() >= op->deadline) return false;
    op->sender = sender->GetFormID();
    op->thread = thread;
    Diag::event(2,"sexlab.bind","op={} thread={} sender={:08X}",op->id,thread,op->sender);
    return op->sender != 0;
}

void on_start_result(RE::StaticFunctionTag*, RE::BSFixedString hook, bool started) {
    const std::lock_guard lock(mutex);
    const auto now = Clock::now();
    if (auto* op = owned(hook); op && now < op->deadline) {
        op->start_accepted = started && op->sender != 0;
        Diag::event(op->start_accepted?2:1,"sexlab.start","op={} thread={} accepted={}",op->id,op->thread,op->start_accepted);
        op->start_failed = !op->start_accepted;
    }
}

bool confirm_stop(RE::StaticFunctionTag*, RE::BSFixedString hook, int thread, RE::TESQuest* sender) {
    if (!sender) return false;
    const std::lock_guard lock(mutex);
    auto* op = owned(hook);
    if (!op || !op->stop_requested || op->stop_called || op->saw_end ||
        op->sender != sender->GetFormID() || op->thread != thread || Clock::now() >= op->deadline) return false;
    op->stop_called = true;
    return true;
}

void on_stop_result(RE::StaticFunctionTag*, RE::BSFixedString hook, bool stopped) {
    const std::lock_guard lock(mutex);
    if (auto* op = owned(hook); op && op->stop_requested)
        op->stop_confirmed = stopped && op->stop_called;
}

class EventSink final : public RE::BSTEventSink<SKSE::ModCallbackEvent> {
    RE::BSEventNotifyControl ProcessEvent(const SKSE::ModCallbackEvent* event,
        RE::BSTEventSource<SKSE::ModCallbackEvent>*) override {
        if (!event || !event->sender) return RE::BSEventNotifyControl::kContinue;
        auto name = std::string_view(event->eventName);
        const bool start = name.starts_with("AnimationStart_");
        if (start) name.remove_prefix(sizeof("AnimationStart_") - 1);
        else if (name.starts_with("AnimationEnd_")) name.remove_prefix(sizeof("AnimationEnd_") - 1);
        else return RE::BSEventNotifyControl::kContinue;

        // This is SexLab's Form.SendModEvent variant: real sender and decimal
        // tid in strArg. The "Hook" ModEvent variant has a different payload.
        const auto arg = std::string_view(event->strArg);
        int thread = -1;
        if (arg.empty()) return RE::BSEventNotifyControl::kContinue;
        const auto [end, ec] = std::from_chars(arg.data(), arg.data() + arg.size(), thread);
        if (ec != std::errc{} || end != arg.data() + arg.size() || thread < 0)
            return RE::BSEventNotifyControl::kContinue;

        const std::lock_guard lock(mutex);
        if (auto* op = owned(name); op && !op->saw_end && op->thread == thread &&
            op->sender == event->sender->GetFormID() && (!start || Clock::now() < op->deadline)) {
            if (start) op->saw_start = true;
            else op->saw_end = true;
            Diag::event(3,"sexlab.callback","op={} thread={} event={}",op->id,thread,start?"start":"end");
        }
        return RE::BSEventNotifyControl::kContinue;
    }
};
EventSink sink;
void released(RE::StaticFunctionTag*,RE::BSFixedString hook,int thread){
    const std::lock_guard lock(mutex);
    if(auto* op=owned(hook);op && op->thread==thread) {
        op->released=true;
        Diag::event(2,"sexlab.release","op={} thread={}",op->id,thread);
    }
}
void actor_free(RE::StaticFunctionTag*,RE::BSFixedString key,RE::Actor* actor){
    if(!actor)return;
    const std::lock_guard lock(mutex);
    auto it=checks.find(actor->GetFormID());
    if(it!=checks.end() && it->second.ticket==std::string_view(key))it->second.free=true;
}

bool bind(VM* vm) {
    if (!vm) return false;
    vm->RegisterFunction("ProbeResult", script, on_probe);
    vm->RegisterFunction("CanPrepare", script, can_prepare);
    vm->RegisterFunction("BindOwned", script, bind_owned);
    vm->RegisterFunction("StartResult", script, on_start_result);
    vm->RegisterFunction("ConfirmStop", script, confirm_stop);
    vm->RegisterFunction("StopResult", script, on_stop_result);
    vm->RegisterFunction("Released",script,released);
    vm->RegisterFunction("ActorFree",script,actor_free);
    bound = true;
    return true;
}

VM* get_vm() {
    auto* vm = RE::SkyrimVM::GetSingleton();
    return vm ? vm->impl.get() : nullptr;
}

template <class... Args>
bool dispatch(const char* method, Args&&... args) {
    auto* vm = get_vm();
    if (!vm) return false;
    RE::BSTSmartPointer<RE::BSScript::IStackCallbackFunctor> result;
    auto arguments = std::unique_ptr<RE::BSScript::IFunctionArguments>(
        RE::MakeFunctionArguments(std::forward<Args>(args)...));
    return vm->DispatchStaticCall(script, method, arguments.get(), result);
}

bool is_adult(RE::Actor* actor) {
    const auto* race = actor ? actor->GetRace() : nullptr;
    return race && !race->IsChildRace() && !actor->IsChild();
}

std::optional<std::vector<RE::Actor*>> resolve(std::string_view payload) {
    if (payload.empty() || payload.size() > 54 || !is_adult(RE::PlayerCharacter::GetSingleton())) return {};
    std::vector<RE::Actor*> actors;
    while (!payload.empty() && actors.size() < 5) {
        const auto comma = payload.find(',');
        const auto number = payload.substr(0, comma);
        RE::FormID id{};
        const auto [end, ec] = std::from_chars(number.data(), number.data() + number.size(), id);
        if (ec != std::errc{} || end != number.data() + number.size() || !id) return {};
        auto* actor = RE::TESForm::LookupByID<RE::Actor>(id);
        if (!is_adult(actor) || actor->IsDead(false) || actor->IsDisabled() || actor->IsDeleted() ||
            !actor->Is3DLoaded() || TravelBridge::ControlsActor(id) || actor->IsInCombat() || actor->GetCurrentScene() ||
            std::ranges::find(actors, actor) != actors.end()) return {};
        actors.push_back(actor);
        if (comma == std::string_view::npos) return actors;
        payload.remove_prefix(comma + 1);
    }
    return {};
}

void notify(NtrHandle* handle, const std::string& operation, std::string_view status) {
    Diag::event(status=="failed"||status=="interrupted"?1:2,"sexlab.state","op={} status={}",operation,status);
    const auto json = std::format("{{\"operation\":\"{}\",\"status\":\"{}\"}}", operation, status);
    char* response{};
    ntr_bridge_v1(handle, 15, reinterpret_cast<const std::uint8_t*>(json.data()), json.size(), &response);
    ntr_string_free_v1(response);
}

void probe(Clock::time_point now) {
    if (!registered || !bound || now < next_probe) return;
    next_probe = now + probe_interval;
    auto* data = RE::TESDataHandler::GetSingleton();
    if (!data || !data->LookupLoadedModByName("SexLab.esm")) return;
    auto* vm = get_vm();
    RE::BSTSmartPointer<RE::BSScript::ObjectTypeInfo> type;
    if (!vm || !vm->GetScriptObjectType(script, type)) return;
    std::string key;
    {
        const std::lock_guard lock(mutex);
        if (!probe_ticket.empty()) probe_ready = false;
        key = probe_ticket = ticket();
    }
    if (!dispatch("Probe", RE::BSFixedString(key))) {
        const std::lock_guard lock(mutex);
        probe_ticket.clear();
        probe_ready = false;
    }
}
}

bool Register() {
    if (registered) return true;
    const auto* papyrus = SKSE::GetPapyrusInterface();
    auto* events = SKSE::GetModCallbackEventSource();
    if (!papyrus || !events || !papyrus->Register(bind)) return false;
    events->AddEventSink(&sink);
    registered = true;
    return true;
}

bool Available() {
    const std::lock_guard lock(mutex);
    return probe_ready.value_or(false);
}

bool ControlsActor(std::uint32_t form_id) {
    const std::lock_guard lock(mutex);
    return active && std::ranges::find(active->actors, form_id) != active->actors.end();
}
bool CanDelete(std::uint32_t id){
    if(ControlsActor(id)) return false;
    auto* data=RE::TESDataHandler::GetSingleton();
    if(!data || !data->LookupLoadedModByName("SexLab.esm"))return true;
    auto* actor=RE::TESForm::LookupByID<RE::Actor>(id);
    if(!actor)return false;
    std::string key;
    {
        const std::lock_guard lock(mutex);
        auto& check=checks[id];
        if(check.expires>Clock::now()){
            if(!check.free)return false;
            checks.erase(id);
            return true;
        }
        key=ticket();
        check={key,Clock::now()+std::chrono::seconds(12),false};
    }
    dispatch("CheckActor",RE::BSFixedString(key),static_cast<RE::Actor*>(actor));
    return false;
}

bool Request(std::string_view operation, std::string_view /*scene*/, std::string_view actors) {
    if (!Available() || operation.empty() || operation.size() > 96 ||
        !std::ranges::all_of(operation, [](char c) {
            return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
                (c >= '0' && c <= '9') || c == '-' || c == '_';
        })) return false;
    auto resolved = resolve(actors);
    if (!resolved) return false;
    std::vector<RE::FormID> actor_ids;
    for (const auto* actor : *resolved) actor_ids.push_back(actor->GetFormID());
    std::string hook;
    {
        const std::lock_guard lock(mutex);
        if (active) return false;
        hook = ticket();
        active.emplace(Operation{std::string(operation), hook, epoch, Clock::now() + start_timeout, std::move(actor_ids)});
    }
    if (dispatch("StartOwned", RE::BSFixedString(hook), std::move(*resolved))) return true;
    const std::lock_guard lock(mutex);
    if (owned(hook)) active.reset();
    return false;
}

bool Stop(std::string_view operation) {
    std::string hook;
    int thread;
    {
        const std::lock_guard lock(mutex);
        if (!active || active->epoch != epoch || active->id != operation || active->saw_end) return false;
        auto& op = *active;
        if (op.stop_requested) return !op.stop_confirmed || *op.stop_confirmed;
        op.stop_requested = true;
        Diag::event(2,"sexlab.stop","op={} thread={}",op.id,op.thread);
        op.deadline = Clock::now() + stop_timeout;
        if (!op.sender) {
            // Papyrus CanPrepare/BindOwned won't authorize the queued start.
            op.stop_confirmed = true;
            return true;
        }
        hook = op.hook;
        thread = op.thread;
    }
    if (dispatch("StopOwned", RE::BSFixedString(hook), int{thread})) return true;
    const std::lock_guard lock(mutex);
    if (auto* op = owned(hook)) op->stop_confirmed = false;
    return false;
}

void Reset() {
    const std::lock_guard lock(mutex);
    ++epoch;
    checks.clear();
    active.reset();
    probe_ticket.clear();
    probe_ready.reset();
    next_probe = {};
}

void Tick(NtrHandle* handle) {
    if (!handle) return;
    const auto now = Clock::now();
    probe(now);
    std::string operation;
    std::string check_hook,stop_id;
    int check_thread=-1;
    bool report_running = false;
    std::string_view terminal;
    std::uint64_t report_epoch{};
    {
        const std::lock_guard lock(mutex);
        if (!active || active->epoch != epoch) return;
        auto& op = *active;
        report_epoch = epoch;
        if (!op.reported_running && op.saw_start && op.start_accepted) {
            op.reported_running = report_running = true;
            if (!op.stop_requested) op.deadline = now + run_timeout;
        }
        if (op.stop_confirmed.value_or(false) && (!op.sender || op.saw_end)) terminal = "stopped";
        else if (op.saw_end && !op.stop_requested && op.reported_running)
            terminal = "ended";
        else if (op.start_failed && (!op.stop_called || op.stop_confirmed || now >= op.deadline)) terminal = "failed";
        else if ((op.saw_end && (op.start_accepted || !op.saw_start || op.stop_requested) &&
                  (!op.stop_called || op.stop_confirmed)) ||
            (op.stop_requested && op.stop_confirmed == false) || now >= op.deadline)
            terminal = op.reported_running ? "interrupted" : "failed";
        if(!terminal.empty() && op.sender && !op.released){
            if(!op.saw_end && !op.stop_requested && now>=op.deadline)stop_id=op.id;
            if(now>=op.check_after){
                check_hook=op.hook;check_thread=op.thread;
                Diag::event(3,"sexlab.wait","op={} thread={} ended={} stop={} timeout={}",op.id,op.thread,op.saw_end,op.stop_requested,now>=op.deadline);
                op.check_after=now+std::chrono::seconds(3);
            }
            // Keep the lease beyond AnimationEnd until the controller actually releases its slot.
            if(now<op.deadline || op.id.empty()) terminal={};
        }
        if (report_running || !terminal.empty()) operation = op.id;
        if(op.released && terminal.empty() && !op.id.empty()) {operation=op.id;terminal="interrupted";}
        if(op.released || (!terminal.empty() && !op.sender)) active.reset();
        else if(!terminal.empty() && stop_id.empty())op.id.clear();
    }
    if(!stop_id.empty()){Stop(stop_id);terminal={};}
    if(!check_hook.empty())dispatch("CheckRelease",RE::BSFixedString(check_hook),int{check_thread});
    if (report_running) notify(handle, operation, "running");
    if (!operation.empty() && !terminal.empty() && report_epoch == epoch) notify(handle, operation, terminal);
}
}
