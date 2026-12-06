use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use crate::client::policy::{Capacity, Policy, WaitingTask};
use crate::client::recording::{Counters, TaskRecord};
use crate::client::workload::{CPU_BUDGET, NUM_WORKERS, Task, TaskKind};
use crate::engine::Pool;

// Two lines: Cpu jobs get first chance so they don't pile up at the end;
// Io jobs (cost 10) fill whatever budget is left.
#[derive(Default)]
pub(crate) struct Solution {
    cpu: VecDeque<WaitingTask>,
    io: VecDeque<WaitingTask>,
}

impl Policy for Solution {
    fn push(&mut self, j: WaitingTask) {
        if j.task.kind == TaskKind::Cpu {
            self.cpu.push_back(j);
        } else {
            self.io.push_back(j);
        }
    }

    fn pop(&mut self, f: Capacity, _t: Duration) -> Option<WaitingTask> {
        // Oldest Cpu job if it fits...
        if let Some(j) = self.cpu.front() {
            if f.fits(j) {
                return self.cpu.pop_front();
            }
        }
        // ...otherwise the oldest Io job if it fits.
        if let Some(j) = self.io.front() {
            if f.fits(j) {
                return self.io.pop_front();
            }
        }
        None
    }

    fn len(&self) -> usize {
        self.cpu.len() + self.io.len()
    }
}

// the engine was missing some stuff so i put it all here, way easier to find :)
impl Solution {
    // A dispatched job reservers one worker slot and its cost until it finish
    pub(crate) fn on_dispatch(c: &mut Counters, t: &Task) {
        c.workers_reserved += 1;
        c.dispatched += 1;
        c.cpu_reserved += t.cpu_cost;
        if c.workers_reserved > c.peak_workers {
            c.peak_workers = c.workers_reserved;
        }
        if c.cpu_reserved > c.peak_cpu {
            c.peak_cpu = c.cpu_reserved;
        }
    }

    // Budget is already reserved at dispatch, this only counts at the start
    pub(crate) fn on_start(c: &mut Counters, _t: &Task) {
        c.started += 1;
    }

    // Free worker slots and budget for the next dispatch
    pub(crate) fn free_cap(c: &Counters) -> Capacity {
        Capacity {
            slots: NUM_WORKERS - c.workers_reserved,
            budget: CPU_BUDGET - c.cpu_reserved,
        }
    }

   //stop only when the producer has sumbitted every job and none is waiting.
    pub(crate) fn should_stop(_c: &Counters, e: bool, z: bool) -> bool {
        e && z
    }

    // Take a job, releasing the channel lock, then run it so all workers run in parallel.
    pub(crate) fn run_worker(
        w: usize,
        rx: Arc<Mutex<mpsc::Receiver<WaitingTask>>>,
        p: Arc<Pool>,
    ) -> Vec<TaskRecord> {
        let mut v = Vec::new();
        loop{
            let next = rx.lock().unwrap().recv();
            let Ok(x) = next else { break };
            let t = x.task;
            let a = p.start_task(w, &t);
            t.run();
            let b = p.finish_task(w, &t);
            v.push(TaskRecord {
                id: t.id,
                kind: t.kind,
                worker_id: w,
                cpu_cost: t.cpu_cost,
                requested_duration_ms: t.duration_ms,
                arrival: x.arrived_at,
                start: a - p.origin(),
                finish: b - p.origin(),
            });
        }
        v
    }
}
