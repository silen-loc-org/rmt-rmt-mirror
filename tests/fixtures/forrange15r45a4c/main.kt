// `step` of an `until` with a non-constant or a non-positive `Int` step (row 15r45a4c): `RangesKt.step(until, k)`, as a
// constant step is. The stdlib throws for a step below 1. Probes s1, s2, s3. Char and Long are not lowered yet.
fun f(n: Int, k: Int) { for (i in 0 until n step k) print(i) }
fun g(n: Int, k: Int) { print("x"); for (i in 3 until n step k * 2) print(i) }
fun h(n: Int, k: Int): Int { var t = 0; for (i in 0 until n step k) t += i; return t }
fun main() { f(7, 2); println(); g(9, 1); println(); println(h(10, 3)); f(7, 0) }
