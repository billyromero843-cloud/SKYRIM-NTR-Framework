#pragma once
#include <cmath>
#include <initializer_list>
#include <optional>

// Only the door probe uses this search. Ordinary placement around an actor
// still uses a short ray relative to the actor's feet.
namespace Entrance {
struct Point { float x,y,z; };
struct Landing { Point point; const char* source; };
struct Stats { unsigned invalid{},floor{},blocked{},close{}; };
inline float distance(Point a,Point b){return std::hypot(a.x-b.x,a.y-b.y);}
inline bool finite(Point p){return std::isfinite(p.x)&&std::isfinite(p.y)&&std::isfinite(p.z);}
inline bool in_range(Point door,Point subject){
    return finite(door)&&finite(subject)&&distance(door,subject)<=2400.f&&std::abs(door.z-subject.z)<384.f;
}

// "marker" is the return destination on the OTHER door. The forward XTEL
// belongs to a different cell and must never be used in this one.
template<class Cast>
std::optional<Landing> find(Point door,Point subject,std::optional<Point> marker,
                            std::optional<Point> portal,Cast cast,Stats& stats){
    if(!in_range(door,subject))return {};
    auto probe=[&](Point p,const char* source,bool anchored)->std::optional<Landing>{
        if(!finite(p)||distance(p,door)>300.f||std::abs(p.z-door.z)>144.f){
            ++stats.invalid;return {};
        }
        // Keep enough room for a real approach, not an immediate arrival.
        if(distance(p,subject)<220.f){++stats.close;return {};}
        const float top=p.z+(anchored?32.f:40.f),bottom=p.z-(anchored?48.f:132.f);
        const float hit=cast({p.x,p.y,top},{p.x,p.y,bottom});
        if(!(hit>0.f&&hit<1.f)){++stats.floor;return {};}
        p.z=top-(top-bottom)*hit+2.f;
        if(!(cast({p.x,p.y,p.z+4},{p.x,p.y,p.z+138})>=1.f)){
            ++stats.blocked;return {};
        }
        for(auto offset:{Point{20,0,0},Point{-20,0,0},Point{0,20,0},Point{0,-20,0}}){
            if(!(cast({p.x,p.y,p.z+64},{p.x+offset.x,p.y+offset.y,p.z+64})>=1.f)){
                ++stats.blocked;return {};
            }
        }
        if(!anchored){
            // No navigation hint: require a clear approach on the room side.
            // Starting a ray at the door pivot itself often hits the closed door.
            const float len=distance(p,door);
            const Point start{door.x+(p.x-door.x)*32/len,door.y+(p.y-door.y)*32/len,p.z+64};
            const Point chest{p.x,p.y,p.z+64};
            if(!(cast(start,chest)>=1.f&&cast(chest,{subject.x,subject.y,subject.z+64})>=1.f)){
                ++stats.blocked;return {};
            }
        }
        return Landing{p,source};
    };
    if(marker)if(auto result=probe(*marker,"return_marker",true))return result;
    if(portal)if(auto result=probe(*portal,"nav_portal",true))return result;
    const float toward=std::atan2(subject.y-door.y,subject.x-door.x);
    for(float r:{88.f,132.f,176.f}){
        for(float turn:{0.f,0.52f,-0.52f,1.05f,-1.05f,1.57f,-1.57f}){
            const Point p{door.x+r*std::cos(toward+turn),door.y+r*std::sin(toward+turn),door.z};
            if(auto result=probe(p,"floor_probe",false))return result;
        }
    }
    return {};
}
}
