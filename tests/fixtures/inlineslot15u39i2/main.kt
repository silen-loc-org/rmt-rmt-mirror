// Row 15u39i2: the temporaries of inline calls in `Poly.plus` (`maxOf`, `List(n) { }`) take other slots than kotlinc's (c14).
data class Poly(val coeffs: List<Long>) {
    operator fun plus(other: Poly): Poly {
        val n = maxOf(coeffs.size, other.coeffs.size)
        return Poly(List(n) { i -> coeffs.getOrElse(i) { 0L } + other.coeffs.getOrElse(i) { 0L } })
    }
}

fun main() {
    println(Poly(listOf(1L, 2L)) + Poly(listOf(5L)))
}
