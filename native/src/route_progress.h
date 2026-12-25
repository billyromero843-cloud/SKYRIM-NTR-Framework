#pragma once
namespace TravelBridge {
// Only for fixed destinations in the same cell. Small oscillations must
// accumulate into a real improvement before resetting the detour window.
struct RouteProgress {
    float best{-1.f};
    double since{};
    bool stalled(double elapsed,float distance) {
        if(best<0 || best-distance>=32.f) {
            best=distance;
            since=elapsed;
        }
        return elapsed-since>=20.;
    }
};
}
