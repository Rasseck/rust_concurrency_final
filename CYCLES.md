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
- **New problem found:** peak budget 220/100. Budget is reserved at start instead of at dispatch.

![Cycle 1 worker activity](images/cycle1-workers.png)

## Cycle 2: Budget fix

- **Problem:** Budget was added in on_start so jobs waiting in the channel 
  did not count. The manager saw free budget and sent too many (peak 220/100)
- **Fix:** add the job's cost in on_dispatch and remove it from on_start so a job
  holds its budget from dispatch until it finishes
- **Tests:** 3 of 17 fail
- **Full run:** 39.9s (was 36.0 s), peak budget 100/100. Slower than Cycle 1 because
  the budget limit is now implemented.
- **Next problem:** the 3 failures happen when there is a gap between arrivals.

![Cycle 2 workers](images/cycle2-workers.png)

## Cycle 3: Stop hiding budget overflow

- **Problem:** free_cap used 100 - cpu_reserved.min(100). The min(100) hid overflow: at 220/100 it 
  quietly reported 0 free instead of showing something was wrong.
- **Fix:** use the client's constant, CPU_BUDGET = cpu_reserved and replace the misleading comments.
- **Tests:** same 3 of 17 fail
- **Full run:** 38.1 s (was 39.9 s) peak budget 100/100, average wait 8.9 s.

![Cycle 3 workers](images/cycle3-workers.png)