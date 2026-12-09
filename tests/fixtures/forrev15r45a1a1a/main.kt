// A reversed progression whose both ends are not a local or a constant (row 15r45a1a1a): the reversed last is stored
// in a temporary first, then the counter is the other end (`Bound::Early`, `Kind::Down` or `Kind::Up`). Probes j1, j2, j3.
fun both(): Int = 3
fun low(): Int = 1
fun f() { for (i in (both()..low()).reversed()) print(i) }
fun k(n: Int) { for (i in (n * 2 downTo low()).reversed()) print(i) }
fun m(n: Int) { for (i in (both()..n).reversed()) print(i) }
fun main() { f(); println(); k(4); println(); m(4); println() }
