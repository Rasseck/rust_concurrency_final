Cycle 0: First Run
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
