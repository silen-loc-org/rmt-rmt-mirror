// Inline calls as the receiver of `takeIf`, `takeUnless` and `also` (row 15u40o2): the inner call's receiver copy
// is freed, so the outer receiver temporary takes its slot. Each variant prints its values, so the run checks
// the stored `Integer` and the branch offsets at run time.
fun firstGap(xs: List<Int?>): Int? = xs.indexOfFirst { it == null }.takeIf { it >= 0 }

fun firstKnown(xs: List<Int?>): Int? = xs.indexOfFirst { it != null }.takeUnless { it < 0 }

fun gapAlso(xs: List<Int?>): Int = xs.indexOfFirst { it == null }.also { println("index $it") }

fun gapLong(xs: List<Long?>): Long? = xs.indexOfFirst { it == null }.toLong().takeIf { it > 0L }

fun main() {
    println(firstGap(listOf(1, null, 3)))
    println(firstGap(listOf(1, 2)))
    println(firstKnown(listOf(null, 2)))
    println(firstKnown(listOf(null, null)))
    println(gapAlso(listOf(1, null)))
    println(gapLong(listOf(1L, null)))
    println(gapLong(listOf(null, 2L)))
}
