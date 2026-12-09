// A reversed `Long` progression whose first element is a local (row 15r45a1a3b): the counter is the end, the guard
// `k > counter` is at the head, the tail `counter == k`, the step is `ldc2_w -1; ladd`. Probes g2, g10.
fun f(k: Long, n: Long) { for (x in (k..n).reversed()) print(x) }
fun g(k: Long) { for (x in (k..5L).reversed()) print(x) }
fun h(k: Long, n: Long) { print("x"); for (x in (k..n).reversed()) print(x) }
fun i(n: Long) { for (x in (0L..n).reversed()) print(x) }
fun main() { f(1L, 4L); println(); g(2L); println(); h(1L, 3L); println(); i(3L); println() }
