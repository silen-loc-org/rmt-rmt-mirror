// Double and Float: NaN and infinity, -0.0 comparisons, float/double mixing in arithmetic, truncating conversions,
// Float.toDouble precision, and rem on doubles.
fun ratio(a: Int, b: Int): Double = a.toDouble() / b

fun main() {
    val x = 0.1 + 0.2
    println(x)
    println(x == 0.3)
    println(1.0 / 0.0)
    println(-1.0 / 0.0)
    println(0.0 / 0.0)
    println(Double.NaN == Double.NaN)
    println(Double.NaN.compareTo(1.0))
    println((0.0 / 0.0).isNaN())
    println(-0.0 == 0.0)
    println(ratio(7, 2))
    println(3.7.toInt() + (-3.7).toInt())
    println((-3.5).toLong())
    println(2.5f * 2)
    val f: Float = 1.1f
    println(f + 1)
    println(f.toDouble())
    println(1e10f)
    println(1.0e21)
    println(100.0 / 3f)
    println(Float.MAX_VALUE * 2)
    println(3.0.coerceAtMost(2.5) + 0.25f)
    println(Math.round(2.5) + Math.round(-2.5))
    println(kotlin.math.floor(-0.5))
    println(12.5.rem(5))
    println(-7.5 % 2)
    println(1.0f / 3 == 0.33333334f)
    println(f.toInt() * 10 + (f * 10).toInt())
}
