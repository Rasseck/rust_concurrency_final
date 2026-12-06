## 0. Perplexity
- The README says everything works, but the team reportedf three problems:
    - Only 1 worker running
    - Budget going over 100
    - Jobs stopping after a quiet pause.
- Files I can edit or change:
    - src/solution.rs
    - src/test.rs
- Each run uses random jobs so times is expeceted to vary.

**Facts from CLIENT.md:**
- 1000 jobs, 8 workers, budget of 100 units.
- The budget is a scheduling limit, not real CPU usage.
- A dispatched job reserves one worker and its cost until it finishes.
- Never more than 8 workers or 100 budget reserved.
- Workers run jobs in parallel.
- Every job is dispatched once and finishes.
- The manager stops only after all jobs have arrived and none are waiting.

The teams reported 3 problems such as only one worker running, budget over 100 and jobs stopping after
a quiet pause. My job is to fix the problems then make the jobs finish faster than the baseline.

## 1. Comprehension
First things I need to take into consideration:
- Fix the problems the team reported first by following CLIENT.md
- I need to make the jobs finish faster than the client's baseline policy.
- I can only change src/solution.rs and src/tests.rs nothing else.
- I need to commit as I go.

I will fix one problem at a time, after each fix, run the tests and a full run,
save the charts, and commit. I need to compare a faster dispatch policy and compare it with baseline which
runs both on the same jobs.

**Starting point:**
- 7 of 17 tests fails
   - bad_policy
   - gap
   - budget_wait
   - workers_accept_tasks_when_arrivals_are_slower_than_processing
   - producer_follows_a_scheduled_arrival_time
   - cpu_budget_limits_expensive_tasks
   - wake
- Full run (cargo run --release): 1000 tasks in 200.10s
    - average wait: 88.7 s
    - peak budget: 35/100, only one job ever ran at a time

Only 2 of 8 workers ever ran jobs

![Cycle 0 worker activity](images/cycle0-workers.png)

## 2. Engagement

## Cycle 2.1: Worker lock held during jobs

- **Problem:** While let kept the channel lock while running each job, so workers ran one at a time.
- **Fix:** take the job first, release the lock, then run it.
- **Tests:** still 7 fail 
- **Full run:** 36.0s (was 200.1 s), all 8 workers busy.
- **New problem found:** peak budget 220/100. Budget is reserved at start instead of at dispatch.

![Cycle 2.1 worker activity](images/cycle1-workers.png)

## Cycle 2.2: Budget fix

- **Problem:** Budget was added in on_start so jobs waiting in the channel 
  did not count. The manager saw free budget and sent too many (peak 220/100)
- **Fix:** add the job's cost in on_dispatch and remove it from on_start so a job
  holds its budget from dispatch until it finishes
- **Tests:** 3 of 17 fail
- **Full run:** 39.9s (was 36.0 s), peak budget 100/100. Slower than Cycle 2.1 because
  the budget limit is now implemented.
- **Next problem:** the 3 failures happen when there is a gap between arrivals.

![Cycle 2.2 workers](images/cycle2-workers.png)

## Cycle 2.3: Stop hiding budget overflow

- **Problem:** free_cap used 100 - cpu_reserved.min(100). The min(100) hid overflow: at 220/100 it 
  quietly reported 0 free instead of showing something was wrong.
- **Fix:** use the client's constant, CPU_BUDGET - cpu_reserved and replace the misleading comments.
- **Tests:** same 3 of 17 fail
- **Full run:** 38.1 s (was 39.9 s) peak budget 100/100, average wait 8.9 s.

![Cycle 2.3 workers](images/cycle3-workers.png)

## Cycle 2.4: Manager stopped during quiet pauses

- **Attempt:** Read should_stop and its comment but did not see why it was wrong. After understanding it I 
  typed the fix, renamed the unused c to _c adn replaced the junior's developer comment with one that make more sense.
- **Consultation:** Consulted Claude on why the 3 remaining tests failed.
  `should_stop` returned true when nothing was waiting AND every job that had
  arrived was finished (|| d) even if the producer still had jobs to
  send. During a pause between arrivals, the manager quit, and later jobs
  were never dispatched. This breaks guarante 5.
- **Implementation:** removed d; should_stop now returns e && z
  (nothing waiting and the producer is done).
  - **Tests:** all 17 pass (was 14).
  - **Full run:** 37.5 s, peak budget 100/100, average wait 8.4 s. About
    the same as before: the full run rarely has a pause long enough to
    trigger the bug. Only the tests with deliberate gaps caught it.

![Cycle 2.4 workers](images/cycle4-workers.png)

## Cycle 2.5: Manager stopped during quiet pauses

- **Attempt:* None of the client's test caught the one worker bug so I added a test for it. My first
  version used a jobs of 20 ms with a 100 ms limit, but it failed on my computer.
- **Consultation:** Consulted Claude. `cargo test` runs tests at the same
  time, and every job is a busy loop, so other tests compete for CPU cores
  and slow it down. A timing test needs a wide gap between "parallel" and
  "one at a time".
- **Implementation:** 8 jobs of 100 ms at once, must finish in under 400 ms
- Fails on the original code, passes with the 2.1 fix
- **Tests:** 18 of 18 pass.

### 2.6 Skip ahead (slower)
- **Starting comparison:** same 1000 jobs, Baseline 41.18 s vs Solution
  41.17 s (+0.03%). Expected about 0%: my policy was still first come,
  first served, the same as Baseline. Differences under ~1–2% are noise.
- **Attempt:** First come, first served wastes budget when a Cpu job (35) at
  the front doesn't fit but Io jobs (10) behind it would. I changed `pop` to
  take the oldest job that fits, even if it's not at the front.
- **Result:** Baseline 38.37 s vs Solution 39.94 s (**−4.10%, slower**).
- **Consultation:** Consulted Claude on why. The task timings show Cpu jobs
  starving:

  | | Cpu mean wait | Io mean wait | Jobs started in the last 5 s |
  |---|---|---|---|
  | Baseline | 9.5 s | 9.2 s | 39 Cpu, 89 Io |
  | Skip ahead | 14.0 s | 2.2 s | 52 Cpu, 0 Io |

  Io jobs fit almost any time, so they kept jumping ahead and Cpu jobs kept
  getting skipped. At the end only Cpu jobs were left, and just 2 fit at a
  time (70/100), so budget and workers sat idle.
- **Implementation:** kept for the record; replaced in 2.7.
- **Lesson:** the best choice at each moment isn't always best for the whole run.

![Cycle 2.6 workers](images/cycle6-workers.png)

### 2.7 Cpu first (faster)
- **Attempt:** Skip ahead starved Cpu jobs. 
  - Idea: give Cpu jobs first chance and let Io jobs fill the gaps. 
  - Two queues: pop takes the oldest Cpu job if it fits, otherwise the oldest Io job if it fits.
- **Consultation:** Consulted Claude on the design (two queues, TaskKind` to sort jobs in `push`, `len` counts both).
- **Implementation:** all 18 tests pass.
  - Run 1: Baseline 40.92 s vs Solution 37.14 s (**+9.22%**)

  | | Cpu mean wait | Io mean wait | Jobs started in the last 5 s |
  |---|---|---|---|
  | Baseline | 9.0 s | 8.3 s | 32 Cpu, 51 Io |
  | Cpu first | 5.4 s | 9.4 s | 16 Cpu, 153 Io |

  Cpu jobs keep moving, and the run ends with small Io jobs that pack the
  budget well, so few workers sit idle at the end.

![Cycle 2.7 workers](images/cycle7-workers.png)

## 3. Discourse

### Alan Sandoval

**Feedback:** His solution was similar to mine, which made the comparison useful.
His Best Fit algorithm (dispatch the most costly job that fits) produced
+7.43%, which is near my Cpu first (+9.22%). The concept was the same,
that the jobs of Cpu come first, followed by the jobs of Io, but he uses
the entire queue every time in `pop()`, while I have two queues, which just
check the front of each. Our views differ on First Fit, he obtained
+2.71%, I obtained -4.10%. We ran our algorithm just one time on random
jobs, which is not enough.

**What I learned:** His concurrent test is based on checking the overlapping of jobs start and end times rather than the time limit like mine did. This solves the problem I encountered in section 2.5 where my test failed in a busy system because of the 127ms vs 100ms limit.

### Armando Sanchez

**Feedback:** He logged his results at the end of each iteration (196 s up
to the point where he locks on to his solution and then 37.9 s),
making it quite easy to observe the impact of each lock. His `pop`
enables processes to jump queues but also considers their waiting time,
so that no process remains stuck forever. This is another approach to
the starvation problem solved by Cpu first and Alan's Best Fit.
According to his comparison, there was ms of difference from Baseline.

## 4. Reflections

What I learned is that the simplest solution does not have to be the
best solution. Giving jobs a chance to jump ahead when the first one
doesn't work sounds like an easy improvement, this was even attempted by
some classmates as well. In my implementation, the system was slower,
as Io jobs would keep jumping ahead, while Cpu jobs would pile up
at the end with only two running simultaneously. It got faster (+9.22%)
only when I gave the Cpu jobs preference. The solution for
silent_pause was similarly logical, keeping `d` in `should_stop`
sounds reasonable, but it only counts jobs that have already arrived, so the
real fix was removing it.

Other things I learned:
- **Bugs can hide each other.** While only one worker ran at a time, the
  budget never went over 100. Fixing the lock exposed the budget bug
  (peak 220/100).
- **A correct fix can make things "slower".** The run went from 36 s to
  40 s after the budget fix, because the 36 s came from breaking the
  limit.
- **Passing tests does not prove that the software works correctly.** The
  client’s tests have passed for all of the cases when jobs were running
  one at a time, so I had to write my own test. Mine didn’t pass on a
  loaded computer; Alan's test verifies if jobs overlap.
- **One run isn't enough.** Alan measured First Fit as faster (+2.71%),
  I measured it as slower (-4.10%). Small differences can flip between
  runs, so results should be repeated and averaged.
- **There's more than one way to prevent starvation.** Armando considered
  how long a job has waited; Alan and I gave expensive jobs priority.
- **Small steps make it easier.** Solving each issue at once
  while measuring the effect, helped to understand the impact of
  each action taken. This approach has helped me detect my own
  errors as well, like running a file that was not saved before.

**What would I do differently?** Start early. I had two weeks but did most 
of the work close to the deadline, leaving no time to average the results 
from several runs for each comparison, start long tasks early so that only 
one long task wouldn't be done last, or combine CPU priority and waiting time.
