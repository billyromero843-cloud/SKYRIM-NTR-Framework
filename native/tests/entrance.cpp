#include "../src/entrance.h"
#include <cassert>
#include <string_view>

using namespace Entrance;
using namespace std::literals;

// Recorded door pivots and reverse XTELs; stub floor, not a Havok integration test.
int main(){
    constexpr Point subject{-574,-757,68};
    constexpr Point doors[]{{-256.93f,-1474.21f,119.87f},{128,-832,120.2f}};
    constexpr Point markers[]{{-256,-1392,68},{64,-832,68}};
    auto floor=[](Point from,Point to){
        return from.z>68&&to.z<68?(from.z-68)/(from.z-to.z):1.f;
    };
    for(int i=0;i<2;++i){
        auto door=doors[i],marker=markers[i];
        Stats stats;
        assert(door.z-38>68);
        auto p=find(door,subject,marker,{},floor,stats);
        assert(p&&p->source=="return_marker"sv&&p->point.z==70);
        p=find(door,subject,{},{},floor,stats);
        assert(p&&p->source=="floor_probe"sv&&std::abs(p->point.z-70)<0.01f);
        assert(!find(door,subject,marker,{},[](Point,Point){return 1.f;},stats));
        assert(stats.floor>0);
        assert(!find(door,subject,marker,{},[&](Point a,Point b){return a.z<b.z?0.5f:floor(a,b);},stats));
        assert(stats.blocked>0);
        assert(!find(door,marker,marker,{},floor,stats));
        assert(stats.close>0);
    }
    Stats stats;
    Point portal{-285.33f,-1326.65f,71.93f};
    Point wrong_cell{21663,-6773,-3327};
    auto p=find(doors[0],subject,wrong_cell,portal,floor,stats);
    assert(p&&p->source=="nav_portal"sv&&stats.invalid==1);
    assert(!find(doors[0],subject,{},{},[&](Point a,Point b){return a.z==b.z?0.f:floor(a,b);},stats));
    assert(!find(doors[0],{5000,0,0},markers[0],{},floor,stats));
    assert(!find(doors[0],{0,0,800},markers[0],{},floor,stats));
}
