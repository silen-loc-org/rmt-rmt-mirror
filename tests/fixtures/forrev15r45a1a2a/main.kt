// A reversed `step` whose first or bound is not a local or a constant (row 15r45a1a2a): a non-stable first is stored
// before the counter, a non-stable bound before the counter when the first is a constant. Probes r1, r2, r4, r5.
fun first(): Int = 0
fun f(n: Int) { for (i in (first()..n step 2).reversed()) print(i) }
fun g(n: Int) { for (i in (0..n * 2 step 2).reversed()) print(i) }
fun h(k: Int, n: Int) { print("x"); for (i in (k..n step 2).reversed()) print(i) }
fun g2(n: Int) { print("x"); for (i in (0..n * 2 step 2).reversed()) print(i) }
fun g3(n: Int) { for (i in (n * 1..5 step 2).reversed()) print(i) }
fun main() { f(7); println(); g(5); println(); h(1, 3); println(); g2(3); println(); g3(2); println() }
