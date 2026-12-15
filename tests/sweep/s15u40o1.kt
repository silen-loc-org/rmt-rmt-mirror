// A `val` local initialized with a constant, read in a lambda (row 15u40o1): the captured safe call keeps its
// null test. Each variant prints its values, so the run checks the boxing at run time.
fun inMap(xs: List<Int?>): List<Int?> {
    val acc: Int? = 10
    return xs.map { x -> acc?.plus(x ?: 0) }
}

fun nullInMap(xs: List<Int?>): List<Int?> {
    val acc: Int? = null
    return xs.map { x -> acc?.plus(x ?: 0) }
}

fun direct(): Int? {
    val acc: Int? = 10
    return acc?.plus(1)
}

fun main() {
    println(inMap(listOf(1, null, 3)))
    println(nullInMap(listOf(1, null, 3)))
    println(direct())
}
