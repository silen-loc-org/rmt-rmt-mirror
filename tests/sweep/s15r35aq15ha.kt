// `?:` on a left side that is a non-null primitive by type (row 15r35aq15ha): kotlinc drops the elvis.
// Run on the null and the non-null path where a nullable value is involved.
fun direct(n: Int): Int = n ?: 0

fun callResult(n: Int): Int = (n + 1) ?: 0

fun bangLocal(k: Int?): Int {
    val x = k!!
    return x ?: 0
}

fun smartCast(k: Int?): Int {
    if (k != null) return k ?: 0
    return -1
}

fun longLeft(n: Long): Long = n ?: 0L

fun doubleLeft(n: Double): Double = n ?: 0.0

fun boolLeft(n: Boolean): Boolean = n ?: false

fun stored(n: Int): Int {
    val r = n ?: 0
    println(r)
    return r
}

fun main() {
    println(direct(3))
    println(callResult(4))
    println(bangLocal(5))
    println(smartCast(6))
    println(smartCast(null))
    println(longLeft(7L))
    println(doubleLeft(2.5))
    println(boolLeft(true))
    println(stored(8))
}
