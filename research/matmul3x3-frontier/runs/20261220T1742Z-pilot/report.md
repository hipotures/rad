# Bounded search validation

[Inputs](../../input-manifest.json) and [reproduction](../../reproduce.md) describe this [run](protocol.json). The [archive](../../evidence/20261220T1742Z-pilot) contains checkpoints, improvements, reference chains and the one-shot telemetry sample.

The initial flat sweep capped at 55 yielded no hits in 52,727 evaluations. Adding a cap of 56 every eighth walk on the same path gave 262,144 proposals, 57,036 evaluations and 181 solved visits, all at 56. The first cost-56 chain was independently checked at 15 + 14 + 13 + 14. The seed cost 55. No better flat result was found. The four-thread repeat reported about 642 walks/s. Definition and two measurement publications took about 13 ms total. Protocol validation and loading into the static renderer's archive model passed. Central display was not inspected.

The 32-walk core test saved improvements at 53, 52 and 51. The seed minimum was already 51. Replaying a checkpoint from walk 5 with a different thread count reproduced both modes byte for byte against single-thread runs. A separate core target 53 stopped after one committed walk. This tests operation and restart, with no inference about unexplored classes.
