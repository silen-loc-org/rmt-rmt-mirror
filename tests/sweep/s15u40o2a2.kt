// Local `val x: T? = if ..` over primitive branches whose every use unboxes: the boxes of the branches are removed.
fun lI(c: Boolean): Int? {
    val x: Int? = if (c) 1 else 2
    return x ?: 0
}

fun lL(c: Boolean): Long? {
    val x: Long? = if (c) 3L else 4L
    return x ?: 0L
}

fun lD(c: Boolean): Double? {
    val x: Double? = if (c) 1.5 else 2.5
    return x ?: 0.0
}

fun lWhen(k: Int): Int? {
    val x: Int? = when (k) {
        0 -> 10
        1 -> 20
        else -> 30
    }
    return x ?: -1
}

fun lTwice(c: Boolean): Int {
    val x: Int? = if (c) 7 else 8
    val a = x ?: 0
    val b = x ?: 1
    return a + b
}

fun main() {
    println(lI(true))
    println(lI(false))
    println(lL(true))
    println(lL(false))
    println(lD(true))
    println(lD(false))
    println(lWhen(0))
    println(lWhen(1))
    println(lWhen(2))
    println(lTwice(true))
    println(lTwice(false))
}
