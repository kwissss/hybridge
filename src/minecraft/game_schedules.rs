use std::time::{Duration, Instant};

use azalea::app::{App, Main, Plugin};
use azalea::ecs::prelude::{Local, World};
use azalea::ecs::schedule::{ScheduleLabel, Schedules, SingleThreadedExecutor};
use azalea::prelude::*;

// The bridge only reads and writes chat, so 20 runs a second are enough, like Minecraft's own ticks.
const MAIN_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
struct MainWhenDue;

// azalea's loop makes about 110 passes a second, also in Limbo, and each pass runs the update
// schedule, which is Main by default. The loop forgets a removed component after two passes, so a
// system in Main can miss a removal from before its own run. azalea's login needs only the
// removals of the same run.
pub(super) struct SlowerMain;

impl Plugin for SlowerMain {
    fn build(&self, app: &mut App) {
        app.add_systems(MainWhenDue, run_main_when_due);
        app.main_mut().update_schedule = Some(MainWhenDue.intern());
    }
}

fn run_main_when_due(world: &mut World, mut due: Local<Option<Instant>>) {
    let now = Instant::now();
    let due_at = due.unwrap_or(now);
    if now < due_at {
        return;
    }
    // The passes come up to 18 ms late, so the next run counts from the time when this one was due.
    *due = Some((due_at + MAIN_INTERVAL).max(now));
    world.run_schedule(Main);
}

// Main and GameTick each run 20 times a second, also in Limbo. The multi-threaded executor wakes
// the threads of its pool for each run, which costs more than the systems themselves, most of all
// on an older CPU, so the systems run on azalea's own thread.
pub(super) struct SingleThreadedSchedules;

impl Plugin for SingleThreadedSchedules {
    fn build(&self, _app: &mut App) {}

    // The other plugins add their schedules in build, so they all exist here.
    fn cleanup(&self, app: &mut App) {
        let mut schedules = app.world_mut().resource_mut::<Schedules>();
        for (_, schedule) in schedules.iter_mut() {
            schedule.set_executor(SingleThreadedExecutor::new());
        }
    }
}
