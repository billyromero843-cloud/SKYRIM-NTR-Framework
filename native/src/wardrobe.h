#pragma once
#include <RE/Skyrim.h>
#include <charconv>
#include <string_view>
#include <vector>
#include "diagnostics.h"

namespace Wardrobe {
inline std::string_view plugin(std::string_view spec) {
    return spec.substr(0,spec.find('|'));
}
// Only used immediately after placement. Never change the shared TESNPC outfit.
inline void apply(RE::Actor& actor,std::string_view spec) noexcept {
    if(!actor.IsDynamicForm() || actor.IsChild())return;
    try {
        auto* data=RE::TESDataHandler::GetSingleton();
        auto* manager=RE::ActorEquipManager::GetSingleton();
        if(!data || !manager)return;
        using Slot=RE::BGSBipedObjectForm::BipedObjectSlot;
        const auto split=spec.find('|');
        bool automatic=split==spec.npos;
        std::vector<RE::TESObjectARMO*> pieces;
        if(!automatic){
            spec.remove_prefix(split+1);
            while(!spec.empty()){
                const auto item=plugin(spec);
                const auto colon=item.find(':');
                uint32_t id{};
                if(colon==item.npos || std::from_chars(item.data(),item.data()+colon,id).ec!=std::errc{})return;
                auto* armor=data->LookupForm<RE::TESObjectARMO>(id,item.substr(colon+1));
                if(!armor){
                    Diag::event(1,"npc.outfit","ref={:08X} invalid ARMO {} using defaults",actor.GetFormID(),item);
                    pieces.clear();automatic=true;break;
                }
                pieces.push_back(armor);
                if(item.size()==spec.size())break;
                spec.remove_prefix(item.size()+1);
            }
        }
        if(automatic){
            for(auto [slot,id]:{std::pair{Slot::kBody,114202u},std::pair{Slot::kFeet,114203u}}){
                if(!actor.GetWornArmor(slot)){
                    if(auto* armor=data->LookupForm<RE::TESObjectARMO>(id,"Skyrim.esm"))pieces.push_back(armor);
                }
            }
        }else{
            for(auto& [object,entry]:actor.GetInventory()){
                if(object && object->As<RE::TESObjectARMO>() && entry.second && entry.second->IsWorn())
                    manager->UnequipObject(&actor,object,nullptr,1,nullptr,false,false,false,true);
            }
        }
        auto inventory=actor.GetInventoryCounts();
        for(auto* piece:pieces){
            if(inventory[piece]<1)actor.AddObjectToContainer(piece,nullptr,1,nullptr);
            manager->EquipObject(&actor,piece,nullptr,1,nullptr,false,false,false,true);
        }
        auto* body=actor.GetWornArmor(Slot::kBody);
        Diag::event(automatic && !body?1:2,"npc.outfit","ref={:08X} mode={} items={} body={:08X}",actor.GetFormID(),
            automatic?"default":pieces.empty()?"none":"custom",pieces.size(),body?body->GetFormID():0);
    } catch(...) {Diag::write(1,"npc.outfit","equipment failed");}
}
}
