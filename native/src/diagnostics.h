#pragma once
#include <atomic>
#include <chrono>
#include <cstdint>
#include <deque>
#include <filesystem>
#include <format>
#include <fstream>
#include <mutex>
#include <string>
#include <string_view>
#include <utility>

// Producers include Papyrus callbacks. No game handles or VM calls cross this boundary.
namespace Diag {
using Clock=std::chrono::steady_clock;
inline std::atomic_uint level{0};
inline std::atomic_bool hud{};
inline std::atomic_uint64_t session{};
inline std::atomic_bool io_error{};
inline constexpr std::size_t capacity=2048;
inline std::mutex guard;
inline std::deque<std::string> pending;
inline std::uint64_t serial{}, dropped{};
inline std::string warning, travel, simulation, focus;
inline Clock::time_point warning_until{}, travel_until{}, focus_until{};
inline const auto start=Clock::now();
inline std::string escape(std::string_view value) {
    std::string out;
    for(unsigned char c:value){
        if(c=='"' || c=='\\')out+='\\';
        if(c<32)out+=std::format("\\u{:04x}",c);
        else out+=static_cast<char>(c);
    }
    return out;
}
inline void configure(unsigned next) {
    std::lock_guard lock(guard);
    level=next;
    if(!next){
        pending.clear();
        dropped=0;
        io_error=false;
    }
    warning.clear();travel.clear();simulation.clear();focus.clear();
}
inline void write(unsigned severity,std::string_view topic,std::string_view text,bool explicit_test=false) noexcept {
    // Verification has queue priority, but always obeys the user's log level.
    if(!severity || severity>level.load())return;
    try{
        while(!text.empty() && (text.back()=='\r'||text.back()=='\n'))text.remove_suffix(1);
        if(text.empty())return;
        if(text.size()>4096){
            size_t n=4096;
            while(n && (static_cast<unsigned char>(text[n])&0xc0)==0x80)--n;
            text=text.substr(0,n);
        }
        std::lock_guard lock(guard);
        if(severity>level.load())return;
        const auto now=Clock::now();
        if(severity==1){warning=std::format("{}: {}",topic,text);warning_until=now+std::chrono::seconds(10);}
        if(topic=="travel.sample"){travel=text;travel_until=now+std::chrono::seconds(3);}
        if(topic=="travel.end")travel.clear();
        if(topic=="sim.stats")simulation=text;
        if(topic=="npc"){focus=text;focus_until=now+std::chrono::seconds(2);}
        if(pending.size()>=capacity){
            ++dropped;
            if(severity>1 && !explicit_test)return;
            pending.pop_front();
        }
        using namespace std::chrono;
        pending.emplace_back(std::format(
            "{{\"ts\":{},\"ms\":{},\"session\":{},\"seq\":{},\"level\":{},\"topic\":\"{}\",\"message\":\"{}\",\"dropped\":{}}}\n",
            duration_cast<milliseconds>(system_clock::now().time_since_epoch()).count(),
            duration_cast<milliseconds>(now-start).count(),session.load(),++serial,severity,escape(topic),escape(text),dropped));
        dropped=0;
    }catch(...){}
}
template<class... Args>
void event(unsigned severity,std::string_view topic,std::format_string<Args...> fmt,Args&&... args) noexcept {
    if(severity>level.load())return;
    try{write(severity,topic,std::format(fmt,std::forward<Args>(args)...));}catch(...){}
}
// Called by the existing 200 ms timer, never by a game/VM callback.
inline void flush(const std::filesystem::path& path,std::uintmax_t limit=8*1024*1024) noexcept {
    if(!level.load())return;
    std::deque<std::string> batch;
    try{
        {
            std::lock_guard lock(guard);
            if(!level.load() || pending.empty())return;
            batch.swap(pending);
        }
        if(std::filesystem::exists(path) && std::filesystem::file_size(path)>=limit){
            for(int i=3;i>=1;--i){
                auto from=path,to=path;
                if(i>1)from+="."+std::to_string(i-1);
                to+="."+std::to_string(i);
                if(std::filesystem::exists(from)){
                    std::filesystem::remove(to);
                    std::filesystem::rename(from,to);
                }
            }
        }
        bool split=false;
        if(std::filesystem::exists(path) && std::filesystem::file_size(path)>0){
            std::ifstream input(path,std::ios::binary);
            input.seekg(-1,std::ios::end);
            split=input.get()!='\n';
        }
        std::ofstream out;
        out.exceptions(std::ios::badbit|std::ios::failbit);
        out.open(path,std::ios::binary|std::ios::app);
        if(split)out<<'\n';
        for(const auto& row:batch)out<<row;
        out.close();
        io_error=false;
    }catch(...){
        io_error=true;
        std::lock_guard lock(guard);
        dropped+=batch.size();
    }
}
}
