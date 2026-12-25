# R106: bushes.py output, sets 2 and 3

Set 1 (smooth, `--foliage original`) is in README.md. Sets 2, 3 and 4 are below, as bushes.py printed them.

## Set 2: default smooth plants, cut-out leaves (what players see)

| Pose | Bush | | Plant px | Moved | Original | Port | Brightness, port/original | Red share, original | Red share, port | Brightness of the rest |
|---|---|---|---|---|---|---|---|---|---|---|
| centre-s | near, bottom | near | 10280 | 1,1 | 81,70,49 | 91,79,56 | 1.13 | 0.406 | 0.403 | 0.93 |
| centre-s | on the ridge | far | 726 | 2,0 | 93,79,51 | 90,74,51 | 0.95 | 0.417 | 0.417 | 1.01 |
| centre-s | right of the board | far | 74 | 1,0 | 92,79,51 | 93,78,55 | 1.00 | 0.416 | 0.412 | 1.03 |
| centre-w | near, bottom | near | 5410 | 0,0 | 68,58,42 | 80,70,51 | 1.20 | 0.404 | 0.400 | 0.68 |
| centre-w | on the skyline | far | 1029 | -1,-1 | 98,84,60 | 102,87,62 | 1.04 | 0.404 | 0.406 | 1.06 |
| ridge | right, near | near | 3036 | -2,0 | 84,75,57 | 75,67,49 | 0.88 | 0.390 | 0.392 | 1.14 |
| ridge | row in the dip | far | 1474 | 1,0 | 88,75,53 | 90,76,55 | 1.02 | 0.408 | 0.407 | 1.01 |
| ridge | left of the dip | far | 599 | 0,0 | 78,67,48 | 81,70,51 | 1.05 | 0.404 | 0.402 | 0.94 |
| lm-billboard_fullbore_05 | big one, right | near | 11410 | 1,0 | 80,70,52 | 86,75,57 | 1.08 | 0.399 | 0.395 | 0.98 |
| lm-billboard_fullbore_05 | in front of the fence | near | 2428 | 1,0 | 67,62,48 | 71,67,51 | 1.07 | 0.376 | 0.373 | 1.10 |
| lm-bleacher_small | left of the stand | far | 778 | 0,0 | 94,80,51 | 92,76,53 | 0.97 | 0.418 | 0.416 | 0.93 |
| lm-bleacher_small | dune, upper | far | 205 | 1,1 | 113,91,60 | 111,88,60 | 0.97 | 0.429 | 0.428 | 1.01 |
| lm-bleacher_small | dune, right | far | 912 | 1,0 | 108,87,57 | 103,84,58 | 0.96 | 0.426 | 0.422 | 0.98 |
| lm-bleacher_long | on the dune, right | far | 1021 | 1,1 | 73,62,40 | 83,71,50 | 1.15 | 0.419 | 0.407 | 0.97 |
| lm-bleacher_long | behind the stand | far | 799 | 1,0 | 87,72,50 | 91,77,54 | 1.05 | 0.416 | 0.411 | 0.95 |
| start | big one | near | 9864 | 1,1 | 126,105,64 | 121,102,64 | 0.97 | 0.427 | 0.422 | 1.01 |
| start | left | near | 2104 | 0,0 | 96,76,50 | 88,73,51 | 0.96 | 0.432 | 0.416 | 1.08 |
| start | middle | near | 2264 | 1,0 | 105,81,50 | 102,81,52 | 1.00 | 0.445 | 0.434 | 1.02 |

- near: 8 bushes. Brightness mean 1.04, 0.88 to 1.20. Red share within -0.016 to +0.002.
- far: 10 bushes. Brightness mean 1.02, 0.95 to 1.15. Red share within -0.012 to +0.002.
- Far rows against 0.90 to 1.10: 9 in, 1 out (lm-bleacher_long, on the dune, right, 1.15).
- The near rows out of range are cut-out models, not the pictures' light: centre-w near (1.20) and ridge near (0.88). centre-w near's crop has the original's compass in it (T104 said so).

## Set 3: sided light on the matched pictures (trial, reverted; `--foliage original`)

| Pose | Bush | | Plant px | Moved | Original | Port | Brightness, port/original | Red share, original | Red share, port | Brightness of the rest |
|---|---|---|---|---|---|---|---|---|---|---|
| centre-s | near, bottom | near | 10066 | 1,0 | 81,70,49 | 84,72,51 | 1.03 | 0.406 | 0.404 | 0.92 |
| centre-s | on the ridge | far | 583 | 1,1 | 91,78,50 | 91,78,50 | 1.00 | 0.418 | 0.417 | 1.00 |
| centre-s | right of the board | far | 72 | 1,0 | 92,78,51 | 97,82,53 | 1.05 | 0.415 | 0.418 | 1.03 |
| centre-w | near, bottom | near | 5461 | 0,0 | 67,58,41 | 73,63,45 | 1.08 | 0.405 | 0.402 | 0.68 |
| centre-w | on the skyline | far | 1237 | 0,0 | 99,85,61 | 102,88,62 | 1.03 | 0.404 | 0.405 | 1.04 |
| ridge | right, near | near | 3061 | 0,-1 | 85,75,57 | 81,70,51 | 0.93 | 0.391 | 0.402 | 1.13 |
| ridge | row in the dip | far | 1448 | 1,0 | 89,75,54 | 93,79,56 | 1.05 | 0.408 | 0.410 | 1.01 |
| ridge | left of the dip | far | 571 | 0,0 | 78,67,48 | 85,73,52 | 1.09 | 0.404 | 0.405 | 0.94 |
| lm-billboard_fullbore_05 | big one, right | near | 11262 | 1,0 | 81,70,52 | 87,76,57 | 1.09 | 0.399 | 0.397 | 0.98 |
| lm-billboard_fullbore_05 | in front of the fence | near | 2498 | 1,0 | 67,63,49 | 68,65,50 | 1.03 | 0.373 | 0.371 | 1.09 |
| lm-bleacher_small | left of the stand | far | 812 | 0,0 | 94,80,51 | 95,80,50 | 1.00 | 0.418 | 0.420 | 0.94 |
| lm-bleacher_small | dune, upper | far | 127 | 2,1 | 115,92,61 | 113,90,60 | 0.99 | 0.429 | 0.429 | 1.01 |
| lm-bleacher_small | dune, right | far | 709 | 1,0 | 107,87,57 | 107,88,57 | 1.01 | 0.426 | 0.427 | 0.98 |
| lm-bleacher_long | on the dune, right | far | 1360 | 1,2 | 75,63,41 | 75,63,41 | 1.01 | 0.419 | 0.419 | 0.95 |
| lm-bleacher_long | behind the stand | far | 936 | 1,1 | 86,71,50 | 81,68,46 | 0.95 | 0.415 | 0.416 | 0.94 |
| start | big one | near | 10010 | 1,1 | 127,105,65 | 126,105,66 | 1.00 | 0.427 | 0.424 | 1.01 |
| start | left | near | 2237 | 0,0 | 97,77,51 | 95,77,52 | 0.99 | 0.433 | 0.424 | 1.07 |
| start | middle | near | 2354 | 1,0 | 106,82,51 | 106,83,53 | 1.01 | 0.445 | 0.436 | 1.02 |

- near: 8 bushes. Brightness mean 1.02, 0.93 to 1.09. Same as set 1 to within .01.
- far: 10 bushes. Brightness mean 1.02, 0.95 to 1.09. All 10 in 0.90 to 1.10.
- The dune row's mask grows from 895 px (set 1) to 1360 px (set 3). See the mask check in README.md.

## Set 4: sided light, default cut-out leaves (trial, reverted; what players see)

| Pose | Bush | | Plant px | Moved | Original | Port | Brightness, port/original | Red share, original | Red share, port | Brightness of the rest |
|---|---|---|---|---|---|---|---|---|---|---|
| centre-s | near, bottom | near | 10280 | 1,1 | 81,70,49 | 91,79,56 | 1.13 | 0.406 | 0.403 | 0.93 |
| centre-s | on the ridge | far | 643 | 1,1 | 92,78,50 | 91,78,50 | 1.00 | 0.418 | 0.415 | 1.00 |
| centre-s | right of the board | far | 79 | 1,0 | 92,79,51 | 95,81,52 | 1.03 | 0.415 | 0.417 | 1.03 |
| centre-w | near, bottom | near | 5410 | 0,0 | 68,58,42 | 80,70,51 | 1.20 | 0.404 | 0.400 | 0.68 |
| centre-w | on the skyline | far | 1029 | -1,-1 | 98,84,60 | 102,87,62 | 1.04 | 0.404 | 0.406 | 1.06 |
| ridge | right, near | near | 3036 | -2,0 | 84,75,57 | 75,67,49 | 0.88 | 0.390 | 0.392 | 1.14 |
| ridge | row in the dip | far | 1456 | 0,0 | 88,75,53 | 91,78,55 | 1.04 | 0.407 | 0.406 | 1.01 |
| ridge | left of the dip | far | 579 | 0,0 | 77,66,48 | 83,71,51 | 1.08 | 0.403 | 0.403 | 0.94 |
| lm-billboard_fullbore_05 | big one, right | near | 11377 | 1,0 | 80,70,52 | 86,75,57 | 1.08 | 0.399 | 0.395 | 0.98 |
| lm-billboard_fullbore_05 | in front of the fence | near | 2429 | 1,0 | 67,62,48 | 71,67,51 | 1.07 | 0.376 | 0.373 | 1.10 |
| lm-bleacher_small | left of the stand | far | 886 | 0,0 | 94,80,51 | 96,82,51 | 1.02 | 0.418 | 0.420 | 0.94 |
| lm-bleacher_small | dune, upper | far | 181 | 1,1 | 113,91,60 | 111,90,59 | 0.99 | 0.429 | 0.428 | 1.01 |
| lm-bleacher_small | dune, right | far | 826 | 1,1 | 106,86,56 | 106,87,56 | 1.00 | 0.426 | 0.426 | 0.98 |
| lm-bleacher_long | on the dune, right | far | 1434 | 1,2 | 75,63,41 | 73,62,40 | 0.98 | 0.419 | 0.417 | 0.95 |
| lm-bleacher_long | behind the stand | far | 982 | 1,1 | 86,71,50 | 80,67,45 | 0.94 | 0.415 | 0.415 | 0.94 |
| start | big one | near | 9866 | 1,1 | 126,105,64 | 121,102,64 | 0.97 | 0.427 | 0.422 | 1.01 |
| start | left | near | 2103 | 0,0 | 96,76,50 | 88,73,51 | 0.96 | 0.432 | 0.416 | 1.08 |
| start | middle | near | 2264 | 1,0 | 105,81,50 | 102,81,52 | 1.00 | 0.445 | 0.434 | 1.02 |

- near: 8 bushes. Brightness mean 1.04, 0.88 to 1.20. Same as set 2.
- far: 10 bushes. Brightness mean 1.01, 0.94 to 1.08. All 10 in 0.90 to 1.10.
- The dune row (lm-bleacher_long, on the dune, right) is 0.98 here, against 1.15 in set 2.
