#include "../src/route_progress.h"
#include <cassert>
int main(){
    TravelBridge::RouteProgress p;
    assert(!p.stalled(0,485));
    assert(!p.stalled(4,422));
    assert(!p.stalled(13,602));
    assert(p.stalled(25,576));
    p={};
    for(int t=0;t<60;t+=2) assert(!p.stalled(t,600-4*t));
    assert(!p.stalled(70,410));
    assert(p.stalled(80,400));
}
