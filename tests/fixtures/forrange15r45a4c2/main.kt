// `until` of a Char or a Long with a constant step below 1: the stdlib's `step` throws at run time
// (`checkStepIsPositive`), so kotlinc calls `RangesKt.step` with the constant, as it does with a non-constant step (row
// 15r45a4c1). Probes b3, b4, b8, d5. An `Int` `until` with a constant step 0 is the same call (row 15r45a4c).
fun a() { for (c in 'a' until 'e' step 0) print(c) }
fun b() { for (c in 'a' until 'e' step -1) print(c) }
fun c() { for (x in 0L until 5L step 0L) print(x) }
fun d() { for (x in 0L until 5L step -2L) print(x) }
fun e(n: Char) { for (c in 'a' until n step 0) print(c); println("after") }
fun f(n: Long) { for (x in 0L until n step 0L) print(x) }
fun g(n: Int) { for (i in 0 until n step 0) print(i) }
fun main() {
    a()
    b()
    c()
    d()
    e('c')
    f(3L)
    g(3)
}
