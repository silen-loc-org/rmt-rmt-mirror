// `step` of an `until` of a Char or a Long: `CharProgression.step(I)` and `LongProgression.step(J)` (row 15r45a4b).
// Probes `cl` and `cl2` (kotlinc output).
fun c1() { for (c in 'a' until 'e' step 2) print(c); println() }
fun c2() { for (c in 'a' until 'e' step 1) { if (c == 'b') continue; print(c) }; println() }
fun c3(n: Char) { for (c in (n until 'z') step 5) print(c); println() }
fun l1(n: Long) { for (x in 0L until n step 2) print(x); println() }
fun l2() { for (x in 0L until 10L step 3L) print(x); println() }
fun l3(n: Long) { for (x in 0L until n step 1L) { if (x == 2L) continue; print(x) }; println() }
fun l4(n: Long): Long { var t = 0L; for (x in 5L until n step 4) t += x; return t }
fun l5(n: Long) { for (x in 1L until n step 2) print(x); println() }
fun l6(n: Int) { for (x in 0L until n.toLong() step 2L) print(x); println() }
fun main() { c1(); c2(); c3('a'); l1(7L); l2(); l3(4L); println(l4(20L)); l5(9L); l6(5) }
