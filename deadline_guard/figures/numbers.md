# Numbers of the evaluation

## Leaving regions

| Quantity | Value |
|---|---|
| equal_load0.8_time2, MDP policy | leaves from 0.80 D, stops at 0.58 D |
| equal_load0.8_time2, guard | leaves from 0.80 D, stops at 0.51 D |
| weights8to1_load0.8_time2, MDP policy | leaves from 0.47 D, stops at 0.91 D |
| weights8to1_load0.8_time2, guard | leaves from 0.53 D, stops at 0.88 D |

## Comparison with the baselines

| Quantity | Value |
|---|---|
| lowest P99 | DART 6, Tian 2, Tian-T 0, DVO 0, round trip 57, DART-G 194 |
| DART-G against DART | better 202, neither 48, worse 9 of 259; P99 reduction median 7.0%, from -7.1% to 39.0% |
| DART-G against Tian | better 242, neither 13, worse 4 of 259; P99 reduction median 22.0%, from -8.3% to 60.6% |
| P99 increase where worse | random_036 8.3%, random_138 3.0%, random_140 7.6%, random_182 5.9% |
| DART-G against Tian-T | better 243, neither 12, worse 4 of 259; P99 reduction median 23.8%, from -8.3% to 60.5% |
| P99 increase where worse | random_036 8.3%, random_138 3.0%, random_140 7.6%, random_182 5.9% |
| DART-G against DVO | better 253, neither 6, worse 0 of 259; P99 reduction median 32.6%, from 1.9% to 73.3% |
| DART-G against round trip | better 186, neither 27, worse 46 of 259; P99 reduction median 11.3%, from -30.6% to 66.7% |
| lowest share of better instances in a group | 83.1% (Tian, mean reconfiguration time, quarter 4) |
| Tian, a job of the most affected class is above the P99 | 7.7 times as likely as the average job (median) |
| Tian-T, a job of the most affected class is above the P99 | 7.2 times as likely as the average job (median) |
| DVO, a job of the most affected class is above the P99 | 11.4 times as likely as the average job (median) |
| DART-G, a job of the most affected class is above the P99 | 3.8 times as likely as the average job (median) |
| DART-G against round trip, different weights | better 133, neither 3, worse 1 of 137 |
| DART-G against round trip, equal weights | better 53, neither 24, worse 45 of 122 |
| classes with the largest weight, different weights, share of all jobs | median 26.5%, from 0.5% to 80.0% |
| classes with the largest weight, different weights, share of the jobs above the P99, round trip | median 98.3%, from 10.2% to 100.0% |
| classes with the largest weight, different weights, share of the jobs above the P99, DART | median 83.9%, from 5.4% to 100.0% |
| classes with the largest weight, different weights, share of the jobs above the P99, DART-G | median 54.0%, from 4.2% to 99.8% |

## Oldest first

| Quantity | Value |
|---|---|
| oldest first, median share of time for reconfigurations | 47% |
| DART, median share of time for reconfigurations | 18% |
| oldest first, P99 more than 60 times the P99 of DART | 17 of 18 |

## Comparison with DART

| Quantity | Value |
|---|---|
| all | better 202, neither 48, worse 9 of 259; P99 reduction median 7.0%, from -7.1% to 39.0% |
| P99 increase where worse | random_004 2.6%, random_032 7.1%, random_042 2.6%, random_044 5.7%, random_090 2.9%, random_093 2.6%, random_125 3.0%, random_130 1.9%, random_144 5.8% |
| small | better 12, neither 0, worse 0 of 12; P99 reduction median 13.1%, from 1.7% to 33.0% |
| stress | better 5, neither 1, worse 0 of 6; P99 reduction median 10.4%, from 1.5% to 14.2% |
| further | better 34, neither 7, worse 0 of 41; P99 reduction median 7.5%, from 2.0% to 18.5% |
| random | better 151, neither 40, worse 9 of 200; P99 reduction median 6.7%, from -7.1% to 39.0% |
| different weights | better 116, neither 17, worse 4 of 137; P99 reduction median 9.0%, from -5.8% to 39.0% |
| equal weights | better 86, neither 31, worse 5 of 122; P99 reduction median 4.7%, from -7.1% to 33.0% |

## Comparison with the MDP policy

| Quantity | Value |
|---|---|
| two configurations, DART-G above the MDP policy | median 2.3%, from 1.3% to 6.1% |
| two configurations, DART-G below DART | median 25.3%, from 2.1% to 33.0% |
| two configurations, gap closed | median 88.6%, from 61.5% to 96.5% |
| three configurations, DART-G above the MDP policy | median 5.1%, from 3.3% to 7.2% |
| three configurations, DART-G below DART | median 4.9%, from 1.7% to 16.0% |
| three configurations, gap closed | median 57.1%, from 25.9% to 74.0% |

## Load and reconfiguration time

| Quantity | Value |
|---|---|
| DART-G against DART | better 38, neither 5, worse 0 of 43 |
| loads9to1, DART-G below DART | median 28.8%, from 0.6% to 56.1% |
| loads9to1, MDP policy below DART | median 30.0%, from 0.8% to 56.4% |
| weights8to1, DART-G below DART | median 23.9%, from 11.6% to 35.2% |
| weights8to1, MDP policy below DART | median 29.4%, from 18.6% to 39.2% |
| equal, DART-G below DART | median 5.0%, from 0.0% to 12.3% |
| equal, MDP policy below DART | median 6.8%, from -1.1% to 15.4% |
| loads9to1_load0.3_time2, below DART | DART-G 0.6%, MDP policy 0.8% |
| loads9to1_load0.95_time2, below DART | DART-G 56.1%, MDP policy 56.4% |
| equal_load0.8_time16, below DART | DART-G 1.0%, MDP policy 2.0% |
| equal_load0.8_time16_exponential, below DART | DART-G 1.3%, MDP policy 2.8% |
| loads9to1_load0.7_time2, share of the jobs above the P99 | low-load class 97.7% with DART, high-load class 37.1% with DART-G and 43.0% with the MDP policy |
| loads9to1_load0.8_time2, share of the jobs above the P99 | low-load class 99.7% with DART, high-load class 40.5% with DART-G and 41.4% with the MDP policy |
| loads9to1_load0.9_time2, share of the jobs above the P99 | low-load class 100.0% with DART, high-load class 36.6% with DART-G and 36.6% with the MDP policy |
| loads9to1_load0.95_time2, share of the jobs above the P99 | low-load class 100.0% with DART, high-load class 22.3% with DART-G and 26.9% with the MDP policy |
| MDP policy not below DART | equal_load0.95_time2 |
| gap closed where the MDP policy is 3% below DART, 35 points | median 81.3%, from 35.2% to 99.3% |
| largest distance to the MDP policy | 13.7% (weights8to1_load0.3_time2) |

## Guard with another scheduler

| Quantity | Value |
|---|---|
| round trip, with the guard against without | better 171, neither 40, worse 48 of 259 |
| equal weights where worse | 44 of 48 |
| round trip against DART, stress | better 0, neither 0, worse 6 of 6; P99 increase median 39.8%, from 28.3% to 79.5% |
| with the guard against DART, stress | better 1, neither 2, worse 3 of 6; P99 increase median 2.8%, from -8.2% to 6.6% |
| share of the difference removed by the guard, stress | median 92.2%, from 89.3% to 129.0% |
| DART-G against the round trip with the guard, different weights | better 118, neither 19, worse 0 of 137; P99 reduction median 11.7%, from -5.0% to 43.3% |
| DART-G against the round trip with the guard, equal weights | better 31, neither 57, worse 34 of 122; P99 reduction median 0.0%, from -26.5% to 14.1% |

## Long reconfigurations

| Quantity | Value |
|---|---|
| 100 random instances with the shortest mean reconfiguration times, DART-G against DART | better 98, neither 2, worse 0 of 100 |
| 100 random instances with the longest mean reconfiguration times, DART-G against DART | better 53, neither 38, worse 9 of 100 |
| P99 increase where worse | random_090 2.9%, random_044 5.7%, random_144 5.8%, random_130 1.9%, random_004 2.6%, random_093 2.6%, random_032 7.1%, random_042 2.6%, random_125 3.0% |
| random instances with equal weights, DART-G against round trip | better 40, neither 23, worse 45 of 108 |
| times above the median where worse | 36 of 45 |

## Arrivals and service times

| Quantity | Value |
|---|---|
| interarrival times with a standard deviation of two or four times the mean | better 14, neither 4, worse 0 of 18 |
| service times with a standard deviation of twice the mean, alone or with interarrival times | better 8, neither 4, worse 6 of 18 |
| P99 increase where worse | two_weights8to1_time2_both2 41.2%, two_weights8to1_time2_services2 38.9%, D_diamond_both2 9.0%, D_diamond_services2 8.5%, F_multipath_trap_both2 12.3%, F_multipath_trap_services2 9.7% |
| deterministic service times | better 7, neither 0, worse 2 of 9 |
| P99 increase where worse | D_diamond_services0 2.4%, E_braid_services0 4.4% |

## Ablation

| Quantity | Value |
|---|---|
| local leaving condition, P99 more than 16 times the P99 of DART-G | 15 of 18 |
| local leaving condition with margin, P99 more than 16 times the P99 of DART-G | 17 of 18 |
| without the last term and with margin, against DART-G | better 0, neither 153, worse 106 of 259; P99 increase median 2.5%, from -1.3% to 27.0% |
| best fixed deadline, against DART-G | better 1, neither 17, worse 0 of 18; P99 increase median -0.8%, from -1.9% to 0.6% |
| without idle position, against DART-G | better 0, neither 18, worse 0 of 18; P99 increase median 0.0%, from -0.4% to 0.7% |
| without T3, against DART-G | better 1, neither 16, worse 1 of 18; P99 increase median 0.0%, from -1.5% to 2.4% |
| without T2, against DART-G | better 0, neither 13, worse 5 of 18; P99 increase median 0.8%, from 0.0% to 6.0% |
| T1 passes for late jobs, against DART-G | better 2, neither 9, worse 7 of 18; P99 increase median 1.3%, from -3.2% to 13.9% |
| DART may also leave, against DART-G | better 3, neither 10, worse 5 of 18; P99 increase median 0.2%, from -2.5% to 29.0% |
| without T2 and T3, against DART-G | better 0, neither 0, worse 18 of 18; P99 increase median 19.6%, from 1.9% to 28.9% |
| without the guard (DART), against DART-G | better 0, neither 1, worse 17 of 18; P99 increase median 11.8%, from 1.5% to 49.2% |
| without T2 and T3, against DART | better 5, neither 2, worse 11 of 18 |

## Other percentiles and the mean

| Quantity | Value |
|---|---|
| P99 of DART-G relative to DART | median -7.0%, from -39.0% to 7.1% |
| P90 of DART-G relative to DART | median 6.8%, from -8.5% to 298.8% |
| mean of DART-G relative to DART | median 4.8%, from -18.7% to 199.0% |
| P99.9 of DART-G relative to DART | median 14.7%, from -33.7% to 256.6% |
| largest P99.9 increase | 256.6% (two_weights8to1_time2) |
| P99.9 of the MDP policy relative to DART, two_weights8to1_time2 | 228.7% |
| P99.9 of the MDP policy relative to DART | median 23.5%, from 0.7% to 228.7% |
| P99.9 with risk 0.001 relative to DART | median -13.4%, from -55.8% to -1.6% |
| P99.9 with risk 0.001 below DART | 14 of 14 |
| P99 below DART, P99.9 with risk 0.001 | 9 of 14 |
| P95 with risk 0.05 relative to DART | median -3.8%, from -11.3% to 1.5% |
| P95 with risk 0.05 below DART | 12 of 14 |
| P99 below DART, P95 with risk 0.05 | 2 of 14 |
