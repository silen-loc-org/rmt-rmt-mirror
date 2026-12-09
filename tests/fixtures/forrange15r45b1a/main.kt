// A `step` with a constant step below 1 on a `..` or `downTo` progression: kotlinc's StepHandler checks the constant at
// compile time and throws `IllegalArgumentException` as the first statement of the loop, so the loop is no code at all
// (the statements after it are dead). Probes b1, b2, b5, b6, b7, b10, d2, d3, d4, e1: the message is "was: <step>.".
fun a(s: Int, n: Int) { for (i in s..n step 0) print(i) }
fun b(s: Int, n: Int) { var t = 0; for (i in 0..n step -1) t += i; println(t) }
fun c(s: Long, n: Long) { for (x in s..n step 0L) print(x); println("after") }
fun d(c: Char) { for (x in 'e' downTo c step 0) print(x) }
fun e(s: Char, n: Char) { for (c in s..n step -2) print(c) }
fun f(n: Int) { for (i in 5 downTo n step 0) print(i) }
fun g(n: Int) { if (n > 0) for (i in 0..n step 0) print(i) }
fun h(): Int { for (i in 0..3 step 0) return i; return -1 }
fun main() {
    a(1, 3)
    b(1, 3)
    c(1L, 3L)
    d('a')
    e('a', 'c')
    f(1)
    g(2)
    h()
}
