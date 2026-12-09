// Every progression shape lifted for rows 15r45a6c1, 15r45a4c1, 15r45a1a3d1, 15r45b1, 15r45a2b1 and 15r45a1a3e,
// each printed so that a wrong counter, bound or step shows in the output.
fun g(s: Int, n: Int) { for (i in s..n step s) print(i); println() }
fun h(s: Int, n: Int) { for (i in s..n step 4) print(i); println() }
fun k(n: Int, step: Int) { for (i in 0..n * 2 step step) print(i); println() }
fun q(n: Int) { for (i in 0..n step 128) print(i); println() }
fun r(n: Int) { for (i in 0..n step 200) print(i); println() }
fun f(): IntRange = 0..3
fun c0(): Char = 'a'
fun l0(): Long = 1L
fun mv(s: Int, n: Int, k: Int) { for (i in s..n step k) print(i); println() }
fun main() {
    // Row 15r45a6c1: an empty constant Char loop with a step of 1, and an empty Long one.
    for (c in 'e'..'a' step 1) print(c)
    for (x in 5L..4L step 1) print(x)
    println()
    // Row 15r45a4c1: `until` with a non-constant step, Char and Long.
    val k2 = 2
    for (c in 'a' until 'e' step k2) print(c)
    println()
    val m = 2L
    for (x in 0L until 9L step m) print(x)
    println()
    // Row 15r45a1a3d1: `step` of a Char or Long progression with a local last.
    val n = 'k'
    for (c in 'a'..n step 2) print(c)
    println()
    val ln = 9L
    for (x in 0L..ln step 2) print(x)
    println()
    for (x in ln downTo 0L step 2) print(x)
    println()
    // Row 15r45b1: a non-constant first, a non-local last, a non-constant step and a constant step above 127.
    g(3, 20)
    h(3, 20)
    k(10, 3)
    q(1000)
    r(1000)
    // Row 15r45a2b1: a `for` over an IntRange value that a call returns.
    for (i in f()) print(i)
    println()
    // Row 15r45a1a3a1 and 15r45a1a3b1: a reversed Char or Long progression whose first element is a call.
    for (c in (c0()..'e').reversed()) print(c)
    println()
    for (x in (l0()..ln).reversed()) print(x)
    println()
    for (x in (l0()..4L).reversed()) print(x)
    println()
    // Row 15r45b1: a step that is a local, the first and the last both locals.
    mv(2, 15, 4)
    mv(2, 15, 1)
    // Row 15r45a1a3e: a reversed `downTo` of a Char, and a reversed `until` of a Long.
    for (c in ('e' downTo 'a').reversed()) print(c)
    println()
    for (x in (0L until ln).reversed()) print(x)
    println()
}
