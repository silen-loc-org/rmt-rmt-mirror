// A named `vararg` given a primitive array is the array itself (no copy), as an `Array` is (row 15u35i).
fun clampAll(lo: Int = 0, hi: Int = 10, vararg xs: Int): List<Int> = xs.map { it.coerceIn(lo, hi) }

fun main() {
    println(clampAll(xs = intArrayOf(-5, 3, 99).toList().toIntArray()))
    println(clampAll(xs = intArrayOf(-5, 3, 99)))
    println(clampAll(hi = 4, xs = intArrayOf(1, 7)))
    println(clampAll(1, 5, 0, 2, 9))
    println(clampAll(hi = 4))
}
