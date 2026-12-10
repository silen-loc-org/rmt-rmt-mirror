// Row 15u39i: integer literals of a generic call take the Long type their parameter expects.
data class Poly(val coeffs: List<Long>)

class Holder(val values: List<Long>)

fun total(xs: List<Long>): Long = xs.sum()

fun main() {
    val p = Poly(listOf(1, 2))
    println(p)
    println(total(listOf(3, 4, 5)))
    println(Holder(listOf(6, 7)).values.map { it * 2 })
    println(Poly(listOf(-1, 0, 3)).coeffs.sumOf { it })
}
