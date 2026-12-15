// A `val` local initialized with a constant, read in a lambda: kotlinc keeps the local boxed and the null test of the
// safe call (row 15u40o1). The same read in the function's own body (no lambda) is folded.
fun inMap(xs: List<Int?>): List<Int?> {
    val acc: Int? = 10
    return xs.map { x -> acc?.plus(x ?: 0) }
}

fun nullInMap(xs: List<Int?>): List<Int?> {
    val acc: Int? = null
    return xs.map { x -> acc?.plus(x ?: 0) }
}

fun inlineOnly(): Int? {
    val acc: Int? = 10
    return listOf(1).map { x -> acc?.plus(x) }.firstOrNull()
}

fun nonInline(xs: List<Int?>): List<Int?> {
    val acc: Int? = 10
    val f = { x: Int? -> acc?.plus(x ?: 0) }
    return xs.map { x -> f(x) }
}

fun direct(): Int? {
    val acc: Int? = 10
    return acc?.plus(1)
}

fun main() {
    println(inMap(listOf(1, null, 3)))
    println(nullInMap(listOf(1, null, 3)))
    println(inlineOnly())
    println(nonInline(listOf(1, null, 3)))
    println(direct())
}
