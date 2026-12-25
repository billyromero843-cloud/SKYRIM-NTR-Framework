use super::*;

// The lease is local to this game session. Save data owns the spawned reference,
// never the live Papyrus operation or a door handle.
#[derive(Default)]
pub(super) struct Visit {
    pub owner: String,
    pub visible_since: Option<(u64, std::time::Instant)>,
    pub door: u32,
    pub cell: u32,
    pub operation: Option<String>,
    pub departing: bool,
    pub interrupted: bool,
    pub cleanup_due: u8,
    pub actor: u32,
    pub exit: u32,
    pub reroute: bool,
    pub retried: bool,
}
impl Visit {
    pub fn walk(&mut self, native: Native, actor: u32, target: u32, departing: bool) -> bool {
        let phase = if departing { "exit" } else { "enter" };
        let operation = format!("visit-{phase}-{}", next_operation());
        let limits = if self.retried {
            "155:110:30"
        } else {
            "155:110:75"
        };
        if target == 0 || call(native, 19, actor, target, &operation, limits) != Ok(1) {
            return false;
        }
        self.operation = Some(operation);
        self.departing = departing;
        if departing {
            self.actor = actor;
            self.exit = target;
        }
        true
    }
    pub fn stop(&mut self, native: Native) {
        if let Some(op) = self.operation.take() {
            let _ = call(native, 20, 0, 0, &op, "");
        }
        *self = Self::default();
    }
}
impl NativeScenes {
    pub(super) fn visit_result(&mut self, op: &str, ok: bool, displacement: f32, crossed: bool) {
        let leaving = self.visit.departing;
        let moved = crossed || displacement >= 32.;
        self.report(
            if ok { 2 } else { 1 },
            "visit.result",
            &format!("op={op} completed={ok} displacement={displacement:.1} crossed={crossed}"),
        );
        self.visit.operation = None;
        if let Some(run) = &mut self.verification {
            if leaving {
                run.released_at = Some(std::time::Instant::now());
            }
            run.travel_failed |= !ok;
            run.log(
                "verify.live",
                !ok,
                &format!(
                    "travel={} completed={ok} op={op} displacement={displacement:.1} crossed={crossed}",
                    if leaving { "exit" } else { "enter" }
                ),
            );
        }
        if self.dev.running || self.dev.cleanup.is_some() {
            self.dev.failed |= !ok;
            self.dev.arrived += u8::from(ok);
            self.dev.walked += u8::from(ok && moved);
        }
        if leaving {
            // The bridge still owns its slot until the callback returns.
            self.visit = visit::Visit {
                cleanup_due: 3,
                ..Default::default()
            };
        } else {
            self.visit.interrupted = !ok;
        }
    }
}
