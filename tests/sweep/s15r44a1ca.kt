// Row 15r44a1c: `Long` operators with an `Int` literal (kotlinc: `iconst; i2l`), and comparisons of a
// `Long`, `Double` or `Float` with an `Int` literal (kotlinc: the literal folded to that kind).
fun scale(x: Long): Long {
    var y = x
    y += 2
    y *= 3
    return y - (-2) + x / 2 + x % 3 + y * 100000
}

fun check(d: Double, f: Float, x: Long): String {
    val a = 2 < x
    val b = x > 2
    val c = d < 2
    val e = 2 < d
    val g = f < 2
    return "$a $b $c $e $g ${x + 0} ${x + 1} ${x and 3}"
}

fun main() {
    println(scale(5))
    println(scale(-7))
    println(check(1.5, 3f, 4L))
    println(check(3.0, 1f, 1L))
    val half = 2.5
    println(half + 2)
    val quarter = 2.5f
    println(quarter * 2)
}
