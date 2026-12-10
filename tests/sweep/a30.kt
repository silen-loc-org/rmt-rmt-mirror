// Floating-point statistics over sensor readings: means, deviations, rounding, and min/max.
import kotlin.math.abs
import kotlin.math.round
import kotlin.math.sqrt

data class Reading(val sensor: String, val celsius: Double)

fun mean(xs: List<Double>): Double = if (xs.isEmpty()) Double.NaN else xs.sum() / xs.size

fun stddev(xs: List<Double>): Double {
    val m = mean(xs)
    var acc = 0.0
    for (x in xs) acc += (x - m) * (x - m)
    return sqrt(acc / xs.size)
}

fun round2(x: Double): Double = round(x * 100) / 100

fun toF(c: Double): Double = c * 9 / 5 + 32

fun Double.pow2(): Double = this * this

fun floorDivDemo(a: Int, b: Int): Int = Math.floorDiv(a, b)

fun main() {
    val readings = listOf(
        Reading("a", 21.5),
        Reading("b", 19.25),
        Reading("a", 22.0),
        Reading("c", -3.75),
        Reading("b", 18.5),
        Reading("a", 23.125),
    )
    val values = readings.map { it.celsius }
    println(round2(mean(values)))
    println(round2(stddev(values)))
    println(mean(emptyList()).isNaN())
    println(values.maxOrNull())
    println(values.minOrNull())
    val bySensor = readings.groupBy({ it.sensor }, { it.celsius })
    for ((s, vs) in bySensor.toSortedMap()) {
        println("$s: n=${vs.size} mean=${round2(mean(vs))} f=${round2(toF(mean(vs)))}")
    }
    val spread = values.max() - values.min()
    println(spread)
    println(abs(-7.5) + 0.5)
    println(Math.floorMod(-7, 3))
    println((-7) % 3)
    println(7.0 % 2.5)
    println(1e3 + 2.5e-1)
    println(0.1 * 3 == 0.3)
    println(Double.MAX_VALUE > 1e308)
    println((2.0).pow2())
    println(3.7.toInt() + (-3.7).toInt())
    println(Math.round(2.5) + Math.round(-2.5))
    println(10.0.div(4).toLong())
    println(floorDivDemo(-9, 4))
    println(values.count { it > 20.0 })
    println(String.format("%.3f", stddev(values)))
}
