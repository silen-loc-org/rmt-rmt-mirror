// Doubles and floats: rounding, NaN and infinity, comparisons, formatting, and compareTo.
import kotlin.math.round
import kotlin.math.sqrt

fun stats(xs: DoubleArray): Triple<Double, Double, Double> {
    val mean = xs.average()
    val variance = xs.sumOf { (it - mean) * (it - mean) } / xs.size
    return Triple(mean, sqrt(variance), xs.maxOrNull() ?: Double.NaN)
}

fun main() {
    val data = doubleArrayOf(2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0)
    val (mean, sd, mx) = stats(data)
    println("mean=$mean sd=$sd max=$mx")
    println(round(2.5) + round(-2.5))
    println(Math.round(2.5) + Math.round(-2.5))
    println(1.0 / 0.0)
    println(-1.0 / 0.0 < 0)
    println(0.0 / 0.0 == 0.0 / 0.0)
    println((0.0 / 0.0).isNaN())
    println(Double.NaN.compareTo(1.0))
    println(0.1 + 0.2)
    println(0.1f + 0.2f)
    println(1e21)
    println(1.0e-5)
    println(100.0.toInt() / 7.0)
    println("%.4f".format(Math.E))
    println("%8.3e".format(123456.789))
    println(3.7.toLong() + (-3.7).toLong())
    println(Float.MAX_VALUE.toDouble() > 3e38)
    println(minOf(1.5, -0.0) == -0.0)
    println(7.0.rem(2.5))
    println(listOf(3.5, -1.25, 2.0).sorted())
    println(2.0.pow(10))
    println(Double.MIN_VALUE > 0.0)
    println((1..4).map { it / 2.0 })
    println(String.format("%06.2f", 3.14159f))
}

fun Double.pow(n: Int): Double = Math.pow(this, n.toDouble())
