// A `for` over a `LongProgression` or `CharProgression` local (row 15r45a2b): `val r = 1L..n step 2` is read in place
// through `getFirst`, `getLast` and `getStep`; `val c = 'a' downTo 'c'` through `CharProgression`. Probes v2, v4, v1, v3.
// A progression that is a call result is not lowered yet (row 15r45a2b1).
fun f(n: Long) { val r = 1L..n step 2; for (i in r) print(i) }
fun g() { val c = 'a' downTo 'c'; for (x in c) print(x) }
fun h(n: Long) { val r = 1L..n; for (i in r) print(i) }
fun k() { val c = 'a'..'e'; for (x in c) print(x) }
fun main() { f(5L); println(); g(); println(); h(4L); println(); k(); println() }
