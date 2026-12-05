## Cycle 0: First Run
- 7 of 17 tests fails
    -bad_policy
    -gap
    -budget_wait
    -workers_accept_tasks_when_arrivals_are_slower_than_processing
    -producer_follows_a_scheduled_arrival_time
    -cpu_budget_limits_expensive_tasks
    -wake
- Full run (cargo run --release): 1000 tasks in 200.10s
    -average wait: 88.7 s
    -peak budget: 35/100, only one job ever ran at a time

Only 2 of 8 workers ever ran jobs

![Cycle 0 worker activity](images/cycle0-workers.png)

## Cycle 1: Worker lock held during jobs

- **Problem:** While let kept the channel lock while running each job, so workers ran one at a time.
- **Fix:** take the job first, release the lock, then run it.
- **Tests:** still 7 fail 
- **Full run:** 36.0s (was 200.1 s), all 8 workers busy.
- **New problem found:** peak budget 220/100. Budget is reserved at astart instead of at dispatch.

![Cycle 1 worker activity](images/cycle1-workers.png)