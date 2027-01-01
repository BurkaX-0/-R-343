# Examples

Open a file with **Open project file** on the start screen, or pick the same example from the list there.

| File | Open this page | You should see |
|---|---|---|
| `quad-1.5kg-hover.gr343` | Multirotor | hover time 14:00 min, hover power 180 W, T/W 2.67 |
| `trainer-2kg.gr343` | Performance | stall speed 7.4 m/s, top speed 24.3 m/s |
| `vtol-3.5kg-transition.gr343` | Mission | total time 12:09 min, 21 Wh used, 86 % of the battery left, transition ends at 11.4 m/s |

The quadcopter appears at once. The other two first solve the airfoil polars, which takes about 10 to 30 seconds on a two-core computer and is then remembered until you close the app.

`requests/` holds the exact calculation inputs the app sends for these projects, with the results above. The test `crates/gr-api/tests/examples.rs` solves them on every change and fails if a result moves by more than 2 %:

```
cargo test --release -p gr-api --test examples -- --nocapture
```

These are made-up aircraft for trying the app, not tested designs.
