// `..` with `Int.MAX_VALUE` as the last (row 15r45a6b): `canOverflow` is true, so the loop is the loop-variable form,
// with no guard for a constant first and the tail `counter == MAX`. Probes m1, m4, x1, x3, x5, e5. The loops stop at a `break`.
fun f() { for (i in 0..Int.MAX_VALUE step 1) { if (i > 2) break; print(i) } }
fun g(n: Int) { for (i in 0..Int.MAX_VALUE step 1) { if (i > n) break; print(i) } }
fun h() { for (i in 0..2147483647) { if (i > 2) break; print(i) } }
fun k(n: Int) { for (i in n..Int.MAX_VALUE) { if (i > 2) break; print(i) } }
fun m() { print("x"); for (i in 0..Int.MAX_VALUE step 1) { if (i > 2) break; print(i) } }
fun main() { f(); println(); g(2); println(); h(); println(); k(1); println(); m(); println() }
