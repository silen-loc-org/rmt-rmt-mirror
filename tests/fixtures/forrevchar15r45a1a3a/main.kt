// A reversed `Char` progression whose first element is a local (row 15r45a1a3a): the counter is the constant or local
// end, the guard `k > counter` is at the head and the tail is `counter == k`, the step is `iconst_m1; iadd; i2c`.
// Probes g1, g3, g10, g7.
fun f(k: Char) { for (c in (k..'e').reversed()) print(c) }
fun g(k: Char, n: Char) { for (c in (k..n).reversed()) print(c) }
fun h(k: Char) { print("x"); for (c in (k..'z').reversed()) print(c) }
fun i(k: Char, n: Char): Int { var t = 0; for (c in (k..n).reversed()) t += c.code; return t }
fun d(c: Char) { for (x in c..'z') print(x) }
fun main() { f('a'); println(); g('a', 'd'); println(); h('x'); println(); println(i('a', 'c')); d('x'); println() }
