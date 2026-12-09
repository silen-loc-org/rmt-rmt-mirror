// `step` of a `Char` `downTo` and of an ascending `Long` `..`, with constant ends (row 15r45a1a3d): `getProgressionLastElement`
// narrowed with `i2c` for `Char`, the step `bipush -2; iadd; i2c`, and for `Long` the `ldc2_w` step with `ladd`. Probes c4, c5.
fun f() { for (c in 'e' downTo 'a' step 2) print(c) }
fun g() { for (x in 1L..5L step 2) print(x) }
fun main() { f(); println(); g(); println() }
