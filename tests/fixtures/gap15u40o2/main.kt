// An inline call as the receiver of another inline call, with no chain variable (row 15u40o2): the inner
// call's receiver copy is freed, so the outer receiver temporary takes its slot.
fun gapA(xs: List<Int?>): Int? = xs.indexOfFirst { it == null }.takeIf { it >= 0 }

fun gapTakeUnless(xs: List<Int?>): Int? = xs.indexOfFirst { it == null }.takeUnless { it < 0 }

fun gapAlso(xs: List<Int?>): Int = xs.indexOfFirst { it == null }.also { println(it) }

fun gapFilter(xs: List<Int?>): Int? = xs.filter { it == null }.size.takeIf { it > 0 }

fun main() {
    println(gapA(listOf(1, null)))
    println(gapA(listOf(1, 2)))
    println(gapTakeUnless(listOf(null, 2)))
    println(gapAlso(listOf(1, null)))
    println(gapFilter(listOf(1, null)))
}
