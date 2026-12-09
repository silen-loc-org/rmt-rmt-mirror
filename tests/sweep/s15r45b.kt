// Progression loops of rows 15r45a1a1a to 15r45c, each with a print on its line and a call on another line.
fun both(): Int = 3
fun low(): Int = 1
fun revBoth(n: Int) { for (i in (both()..low()).reversed()) print(i) }
fun revFirstCall(n: Int) { for (i in (first()..n step 2).reversed()) print(i) }
fun first(): Int = 0
fun revStepDown(n: Int) { for (i in (5..4 step 2).reversed()) print(i) }
fun revCharLocal(k: Char) { print("c"); for (c in (k..'e').reversed()) print(c) }
fun revLongLocal(k: Long, n: Long) { for (x in (k..n).reversed()) print(x) }
fun stepVar(n: Int, s: Int) { print("s"); for (i in 0..n step s) print(i) }
fun stepUntil(n: Int, k: Int): Int { var t = 0; for (i in 0 until n step k) t += i; return t }
fun stepNeg(n: Int, k: Int) { for (i in 0 until n step k) print(i) }
fun maxLoop(n: Int) { for (i in n..Int.MAX_VALUE) { if (i > n + 2) break; print(i) } }
fun maxStep() { print("m"); for (i in 0..Int.MAX_VALUE step 1) { if (i > 2) break; print(i) } }
fun emptyStep() { print("e"); for (i in 5..4 step 1) print(i) }
fun downStepChar() { for (c in 'e' downTo 'a' step 2) print(c) }
fun stepLongAsc() { print("L"); for (x in 1L..5L step 2) print(x) }
fun stepOneLong() { for (x in 1L..5L step 1) print(x) }
fun longDown(n: Long) { for (x in n downTo 0L) print(x) }
fun longUntil() { for (x in 0L until 4L) print(x) }
fun longFirstTerm(n: Long) { for (x in 0L..n) print(x) }
fun valueLongProg(n: Long) { val r = 1L..n step 2; for (i in r) print(i) }
fun valueCharProg() { val c = 'a' downTo 'c'; for (x in c) print(x) }
fun reversedLong(n: Long) { print("x"); for (x in (0L..n).reversed()) print(x) }
fun reversedUntil(n: Int) { print("u"); for (x in (0 until n).reversed()) print(x) }
fun sumStep(n: Int, s: Int): Int { var t = 0; for (i in 0..n step s) t += i; return t }

fun main() {
    revBoth(0); println()
    revFirstCall(7); println()
    revStepDown(0); println()
    revCharLocal('a'); println()
    revLongLocal(1L, 4L); println()
    stepVar(5, 2); println()
    println(stepUntil(10, 3))
    stepNeg(7, 2); println()
    maxLoop(1); println()
    maxStep(); println()
    emptyStep(); println()
    downStepChar(); println()
    stepLongAsc(); println()
    stepOneLong(); println()
    longDown(3L); println()
    longUntil(); println()
    longFirstTerm(3L); println()
    valueLongProg(5L); println()
    valueCharProg(); println()
    reversedLong(3L); println()
    reversedUntil(3); println()
    println(sumStep(9, 4))
    stepVar(3, 0)
}
