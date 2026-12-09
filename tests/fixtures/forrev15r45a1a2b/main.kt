// An empty constant reversed `step` (row 15r45a1a2b): the counter is `getProgressionLastElement(5, 4, 2)` and the guard
// `5 > counter` exits at the head. Probes e3, e11, e12, e13.
fun f() { for (i in (5..4 step 2).reversed()) print(i) }
fun g() { print("x"); for (i in (5..4 step 2).reversed()) print(i) }
fun h() { for (i in (5..-3 step 3).reversed()) print(i) }
fun k() { for (i in (0..0 step 2).reversed()) print(i) }
fun main() { f(); println(); g(); println(); h(); println(); k(); println() }
