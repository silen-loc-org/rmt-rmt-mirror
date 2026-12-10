// Row 15u39i: integer literals in a generic call take the `Long` type of the parameter they are passed for.
data class Poly(val coeffs: List<Long>)

class Holder(val values: List<Long>)

fun total(xs: List<Long>): Int = xs.size

fun main() {
    val p = Poly(listOf(1, 2))
    println(p)
    println(total(listOf(3, 4, 5)))
    println(Holder(listOf(6, 7)).values)
}
