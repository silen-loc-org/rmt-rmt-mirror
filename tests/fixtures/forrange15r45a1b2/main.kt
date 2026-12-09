// A reversed loop after a statement of the same line: the loop marks its line again at the counter's first store
// when an inline call (`print`) reset the last line (row 15r45a1b2). Not after a plain `var` (`var t = 0; for ..`).
// Probes `e1d`, `i1`, `i2`, `sl`, `sl2`, `sl3`, `sl4` (kotlinc output).
fun l1() { print("x"); for (x in (0L..3L).reversed()) print(x) }
fun l2(n: Long) { print("x"); for (x in (0L..n).reversed()) print(x) }
fun i1() { print("x"); for (x in (0..3).reversed()) print(x) }
fun i2(n: Int) { print("x"); for (x in (0..n).reversed()) print(x) }
fun i3(n: Int, k: Int) { print("x"); for (x in (n downTo k).reversed()) print(x) }
fun i4(n: Int) { print("x"); for (x in (0..n step 2).reversed()) print(x) }
fun i5(n: Int) { print("x"); for (x in 0..n) print(x) }
fun i6(n: Int) { print("x"); for (x in n downTo 0) print(x) }
fun i7(n: Int) { print("x"); for (x in (0 until n).reversed()) print(x) }
fun s1(n: Int) { print("x"); for (x in 0 until n step 2) print(x) }
fun v1(n: Int): Int { var t = 0; for (x in (0..n).reversed()) t += x; return t }
fun v2(n: Int): Int { var t = 0; for (x in 0 until n step 2) t += x; return t }
fun v3(n: Long): Long { var t = 0L; for (x in 5L until n step 4) t += x; return t }
fun u1(n: Int) { println(n); for (x in 0 until n step 2) print(x) }
fun main() {
    l1(); println(); l2(3L); println(); i1(); println(); i2(2); println(); i3(3, 1); println()
    i4(5); println(); i5(2); println(); i6(2); println(); i7(3); println(); s1(5); println()
    println(v1(4)); println(v2(9)); println(v3(9L)); u1(5); println()
}
