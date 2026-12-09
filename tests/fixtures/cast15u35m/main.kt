// A cast of an erased array to a generic array of a nullable type parameter.
fun <T> fill(n: Int, make: (Int) -> T): Array<T?> {
    val out = arrayOfNulls<Any>(n)
    for (i in 0 until n) out[i] = make(i)
    @Suppress("UNCHECKED_CAST")
    return out as Array<T?>
}

fun main() {
    val filled = fill(3) { it * it }
    println(filled.toList())
}
