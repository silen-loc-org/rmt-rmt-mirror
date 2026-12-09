// Progression shapes lifted for rows 15r45a1a3a2, 15r45a1a3b2, 15r45a2b2, 15r45a4c2, 15r45b1a, 15r45c1a. A step below 1 throws
// at run time: each throw is caught and its message printed, so the program output shows it.
fun f(): Char = 'a'
fun h(): Char = 'e'
fun g(): Char = 'c'
fun fl(): Long = 1L
fun hl(): Long = 4L
fun gl(): Long = 3L
fun lr(): LongRange = 1L..5L
fun cr(): CharRange = 'a'..'e'
fun ip(): IntProgression = 0..10 step 3
fun lp(): LongProgression = 1L..9L step 2
fun cp(): CharProgression = 'e' downTo 'a' step 2
fun sb(s: Int, n: Int) { for (i in s..n step 0) print(i) }
fun sd(c: Char) { for (x in 'e' downTo c step 0) print(x) }
fun sl(s: Long, n: Long) { for (x in s..n step -2L) print(x) }
fun tc(n: Char) { for (c in 'a' until n step 0) print(c) }
fun tl(n: Long) { for (x in 0L until n step 0L) print(x) }
fun cc(n: Char) { for (c in 'a'..n) print(c); println() }
fun cu(n: Char) { for (c in 'a' until n) print(c); println() }
fun rd(n: Int) { for (i in (n downTo 0 step 2).reversed()) print(i); println() }
fun cs(n: Char) { for (c in 'a'..n step 1) print(c); println() }
fun cv(n: Char) { var t = 0; for (c in 'b'..n) t += c.code; println(t) }
fun main() {
    for (n in listOf(' ', 'c', 'e')) { cc(n); cu(n); cs(n); cv(n) }
    try { sb(1, 3) } catch (e: IllegalArgumentException) { println(e.message) }
    try { sd('a') } catch (e: IllegalArgumentException) { println(e.message) }
    try { sl(1L, 3L) } catch (e: IllegalArgumentException) { println(e.message) }
    try { tc('e') } catch (e: IllegalArgumentException) { println(e.message) }
    try { tl(3L) } catch (e: IllegalArgumentException) { println(e.message) }
    for (c in (f()..h()).reversed()) print(c)
    println()
    for (c in (f()..g()).reversed()) print(c)
    println()
    for (x in (fl()..hl()).reversed()) print(x)
    println()
    for (x in (fl()..gl()).reversed()) print(x)
    println()
    for (x in (fl()..hl()).reversed()) print(x)
    println()
    for (x in lr()) print(x)
    println()
    for (c in cr()) print(c)
    println()
    for (i in ip()) print(i)
    println()
    for (x in lp()) print(x)
    println()
    for (c in cp()) print(c)
    println()
    rd(9)
    // Row 15r45a1a2c: a reversed `step` of a `downTo`, and of a Char or Long `..` with a constant first.
    for (i in (10 downTo 0 step 3).reversed()) print(i)
    println()
    for (c in ('e' downTo 'a' step 2).reversed()) print(c)
    println()
    for (x in (10L downTo 0L step 3).reversed()) print(x)
    println()
    for (x in (0L..9L step 2).reversed()) print(x)
    println()
    for (c in ('a'..'e' step 2).reversed()) print(c)
    println()
    for (i in (9 downTo 0 step 2).reversed()) print(i)
    println()
}
