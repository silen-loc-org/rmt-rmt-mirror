// Nullable results of `if` expressions over primitive branches: returned, stored in a local, passed on, and as an elvis.
fun pickD(c: Boolean, a: Int, b: Int): Double? = if (c) a.toDouble() else b.toDouble()

fun pickI(c: Boolean): Int? = if (c) 1 else 2

fun localI(c: Boolean): Int? {
    val x: Int? = if (c) 1 else 2
    return x
}

fun takeI(x: Int?) = x

fun argI(c: Boolean): Int? = takeI(if (c) 1 else 2)

fun elvisR(z: Int?, c: Boolean): Int? = z ?: if (c) 1 else 2

fun medianOf(xs: List<Int>): Double? {
    if (xs.isEmpty()) return null
    val sorted = xs.sorted()
    val mid = sorted.size / 2
    return if (sorted.size % 2 == 0) (sorted[mid - 1] + sorted[mid]) / 2.0 else sorted[mid].toDouble()
}

fun main() {
    println(pickD(true, 3, 4))
    println(pickD(false, 3, 4))
    println(pickI(true))
    println(localI(false))
    println(argI(true))
    println(elvisR(null, false))
    println(elvisR(7, true))
    println(medianOf(listOf(3, 1, 2, 10)))
    println(medianOf(listOf(3, 1, 2)))
    println(medianOf(emptyList()))
}
