#pragma once
// One foreground encounter. Only the hit counter and VM ticket cross threads.
namespace Encounter {
using Clock = std::chrono::steady_clock;
using Actor = RE::Actor;
using Flags = Actor::BOOL_FLAGS;
enum Result : unsigned { None, Running, Condition, Timeout, Interrupted, Victory, Defeat, Escaped };
struct Member {
    RE::ActorHandle handle;
    bool addedEssential{};
    bool addedConfidence{};
};
// NordMalePreset01 has Cowardly AI. Only change the individual, scene-owned
// reference; never edit the shared TESNPC or make it hostile to bystanders.
inline bool practiceActor(Actor* a){
    return a && a->IsDynamicForm() && a!=RE::PlayerCharacter::GetSingleton() &&
        a->GetBaseObject() && a->GetBaseObject()->GetFormID()==0x1750C;
}
constexpr auto confidence=RE::ActorValue::kConfidence;
constexpr auto temporary=RE::ACTOR_VALUE_MODIFIER::kTemporary;
constexpr float fearless=static_cast<float>(RE::ACTOR_CONFIDENCE::kFoolhardy);
inline void prepare(Member& m,Actor* a){
    auto* values=a->AsActorValueOwner();
    if(values->GetActorValue(confidence)==0.f && a->GetActorValueModifier(temporary,confidence)==0.f){
        values->RestoreActorValue(temporary,confidence,fearless);
        m.addedConfidence=a->GetActorValueModifier(temporary,confidence)==fearless;
    }
    Diag::event(2,"battle.practice","ref={:08X} confidence={} adjusted={}",
        a->GetFormID(),values->GetActorValue(confidence),m.addedConfidence);
}
struct Battle {
    std::vector<Member> group; // defender first
    unsigned hits{}, health{}, seconds{};
    bool all{}, engaged{};
    Clock::time_point started{}, stopping{}, quiet{};
    Result outcome{};
};
inline Battle battle;
inline std::atomic<int> active{};
inline int serial=int(Clock::now().time_since_epoch().count() & 0x3fffffff);
inline bool allowed(RE::StaticFunctionTag*,int id){ return id && id==active.load(); }
inline bool bind(RE::BSScript::IVirtualMachine* vm){
    vm->RegisterFunction("Allowed","NTRCombatBridge",allowed);
    return true;
}
struct Counter : RE::BSTEventSink<RE::TESHitEvent> {
    std::mutex lock;
    std::unordered_set<unsigned> sources;
    unsigned target{}, count{};
    bool blocked{};
    RE::BSEventNotifyControl ProcessEvent(const RE::TESHitEvent* e,RE::BSTEventSource<RE::TESHitEvent>*) override {
        auto ticket=active.load();
        if(ticket && e && e->target && e->cause){
            std::lock_guard guard(lock);
            if(active.load()==ticket && e->target->GetFormID()==target && sources.contains(e->cause->GetFormID()) &&
               (blocked || !e->flags.any(RE::TESHitEvent::Flag::kHitBlocked))) ++count;
        }
        return RE::BSEventNotifyControl::kContinue;
    }
} inline counter;
inline bool usable(Actor* a){
    auto* p=RE::PlayerCharacter::GetSingleton();
    return p && a && !a->IsDeleted() && !a->IsMarkedForDeletion() && !a->IsDisabled() &&
        a->Is3DLoaded() && a->GetRace() && !a->IsChild() && !a->GetRace()->IsChildRace() &&
        a->GetParentCell() && a->GetParentCell()==p->GetParentCell();
}
// Percent + 1; zero denotes missing data.
inline unsigned stat(Actor* actor,std::string_view key){
    if(!usable(actor)) return 0;
    using V=RE::ActorValue;
    auto v=key=="health"?V::kHealth:key=="stamina"?V::kStamina:V::kMagicka;
    auto* owner=actor->AsActorValueOwner();
    if(!owner)return 0;
    float max=owner->GetPermanentActorValue(v)+actor->GetActorValueModifier(RE::ACTOR_VALUE_MODIFIER::kTemporary,v);
    float value=owner->GetActorValue(v);
    if(!std::isfinite(value)||!std::isfinite(max)||max<=0)return 0;
    return 1+unsigned(std::clamp(value/max,0.f,1.f)*100.f);
}
inline bool member(Actor* actor){
    for(auto& m:battle.group)if(m.handle.get().get()==actor)return true;
    return false;
}
inline bool foreign(Actor* actor){
    auto t=actor->GetActorRuntimeData().currentCombatTarget.get();
    if(t && !member(t.get()))return true;
    if(auto* g=actor->GetCombatGroup()){
        RE::BSReadLockGuard guard(g->lock);
        for(auto& enemy:g->targets){
            auto a=enemy.targetHandle.get();
            if(a && !member(a.get()))return true;
        }
    }
    return false;
}
inline void disengage(){
    active.store(0);
    for(auto& m:battle.group){
        auto a=m.handle.get();
        if(a && a->IsInCombat() && !foreign(a.get()))a->StopCombat();
    }
}
inline void clear(){
    disengage();
    for(auto& m:battle.group)if(auto a=m.handle.get()){
        if(m.addedEssential)a->GetActorRuntimeData().boolFlags.reset(Flags::kEssential);
        // The temporary modifier may already be gone after loading a save.
        if(m.addedConfidence && practiceActor(a.get()) && a->GetActorValueModifier(temporary,confidence)>=fearless)
            a->AsActorValueOwner()->RestoreActorValue(temporary,confidence,-fearless);
    }
    battle={};
}
inline bool begin(unsigned target,unsigned flags,std::string_view list,const char* options){
    auto* vm=RE::SkyrimVM::GetSingleton();
    if(!vm || !vm->impl || serial==INT32_MAX || (!battle.group.empty()&&!battle.outcome))return false;
    Battle next;
    if(sscanf_s(options,"%u:%u:%u",&next.hits,&next.health,&next.seconds)!=3)return false;
    next.all=(flags&4)!=0;
    std::unordered_set<unsigned> ids;
    auto add=[&](unsigned id){
        auto* a=RE::TESForm::LookupByID<Actor>(id);
        if(!usable(a)||a->IsDead(false)||a->IsInCombat()||a->IsGhost()||a->GetCurrentScene()||
           TravelBridge::ControlsActor(id)||SexLabBridge::ControlsActor(id))return false;
        next.group.push_back({a->GetHandle()});
        return true;
    };
    if(!add(target))return false;
    while(!list.empty()){
        auto at=list.find(',');
        auto part=list.substr(0,at);
        unsigned id{};
        if(std::from_chars(part.data(),part.data()+part.size(),id).ec!=std::errc{} ||
           id==target || !ids.insert(id).second || !add(id)) return false;
        if(at==list.npos)break;
        list.remove_prefix(at+1);
    }
    if(ids.empty())return false;
    clear();
    battle=std::move(next);
    battle.started=Clock::now();
    {
        std::lock_guard guard(counter.lock);
        counter.sources=std::move(ids);counter.count=0;
        counter.target=target;counter.blocked=(flags&2)!=0;
    }
    if(flags&1)for(auto& m:battle.group){
        auto a=m.handle.get();
        if(a && a.get()!=RE::PlayerCharacter::GetSingleton() && !a->IsEssential() &&
            !a->GetActorRuntimeData().boolFlags.any(Flags::kEssential)){
            a->GetActorRuntimeData().boolFlags.set(Flags::kEssential);
            m.addedEssential=true;
        }
    }
    auto defender=battle.group.front().handle.get();
    if(!defender){clear();return false;}
    const bool counterattack=(flags&8) && practiceActor(defender.get());
    if(counterattack)prepare(battle.group.front(),defender.get());
    for(size_t i=1;i<battle.group.size();++i){
        auto attacker=battle.group[i].handle.get();
        if(!attacker){clear();return false;}
        if(practiceActor(attacker.get()))prepare(battle.group[i],attacker.get());
    }
    active.store(++serial);
    auto engage=[&](Actor* source,Actor* opponent){
        auto args=std::unique_ptr<RE::BSScript::IFunctionArguments>(RE::MakeFunctionArguments(
            static_cast<Actor*>(source),static_cast<Actor*>(opponent),int(serial)));
        RE::BSTSmartPointer<RE::BSScript::IStackCallbackFunctor> result;
        return vm->impl->DispatchStaticCall("NTRCombatBridge","Engage",args.get(),result);
    };
    for(size_t i=1;i<battle.group.size();++i){
        auto attacker=battle.group[i].handle.get();
        if(!attacker || !engage(attacker.get(),defender.get()) ||
            (counterattack && i==1 && !engage(defender.get(),attacker.get()))){
            clear();return false;
        }
    }
    Diag::event(2,"battle.start","defender={:08X} attackers={} counterattack={}",target,battle.group.size()-1,counterattack);
    return true;
}
inline unsigned poll(){
    using namespace std::chrono_literals;
    auto& b=battle;
    if(b.group.empty())return b.outcome;
    auto now=Clock::now();
    unsigned count;
    {std::lock_guard guard(counter.lock);count=counter.count;}
    if(!b.outcome){
        bool alive=false;
        for(size_t i=0;i<b.group.size();++i){
            auto a=b.group[i].handle.get();
            if(!usable(a.get())){b.outcome=Escaped;break;}
            if(a->IsInCombat() && foreign(a.get())){b.outcome=Interrupted;break;}
            bool down=a->IsDead(false)||a->GetActorRuntimeData().boolFlags.any(Flags::kInBleedoutAnimation);
            if(!i && down){b.outcome=Defeat;break;}
            if(i && !down)alive=true;
            if(i && a->IsInCombat())b.engaged=true;
        }
        auto hp=stat(b.group.front().handle.get().get(),"health");
        const bool hit=b.hits && count>=b.hits, low=b.health && hp && hp<=b.health+1;
        if(!b.outcome){
            if(!alive)b.outcome=Victory;
            else if((b.engaged||count) && (b.all?((!b.hits||hit)&&(!b.health||low)):(hit||low)))b.outcome=Condition;
            else if(now-b.started>=std::chrono::seconds(b.seconds))b.outcome=Timeout;
            else if(!b.engaged&&!count&&now-b.started>8s)b.outcome=Interrupted;
        }
        if(!b.outcome)return Running;
        b.stopping=now;
        Diag::event(2,"battle.end","result={} hits={} hp+1={}",unsigned(b.outcome),count,hp);
    }
    disengage();
    bool busy=false;
    for(auto& m:b.group)if(auto a=m.handle.get();a && a->IsInCombat())busy=true;
    if(busy)b.quiet={};
    else if(!b.quiet.time_since_epoch().count())b.quiet=now;
    if(now-b.stopping>8s){clear();return None;}
    if(busy||now-b.quiet<750ms)return Running;
    auto result=b.outcome;
    clear();battle.outcome=result;
    return result;
}
}
