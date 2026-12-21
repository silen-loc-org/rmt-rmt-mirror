data class Circle(val r: Double) {
    fun area(): Double = Math.PI * Math.pow(r, 2.0)
    fun circumference(): Double = 2 * Math.PI * r
}

fun hypot3(a: Double, b: Double, c: Double): Double = Math.sqrt(a * a + b * b + c * c)

fun roundTo(x: Double, digits: Int): Double {
    val f = Math.pow(10.0, digits.toDouble())
    return Math.round(x * f) / f
}

fun stats(xs: DoubleArray): String {
    val mean = xs.average()
    val variance = xs.sumOf { (it - mean) * (it - mean) } / xs.size
    return String.format("mean=%.3f sd=%.3f", mean, Math.sqrt(variance))
}

fun main() {
    val c = Circle(2.0)
    println(String.format("area=%.4f circ=%.4f", c.area(), c.circumference()))
    println("hypot=${hypot3(2.0, 3.0, 6.0)}")
    println("round=${roundTo(3.14159, 2)} ${roundTo(2.5, 0)}")
    println("max=${Math.max(3, 9)} min=${Math.min(-2L, 4L)} abs=${Math.abs(-7.5)}")
    println("floor=${Math.floor(-2.5)} ceil=${Math.ceil(-2.5)} signum=${Math.signum(-3.0)}")
    println("floorDiv=${Math.floorDiv(-7, 2)} floorMod=${Math.floorMod(-7, 2)}")
    println("pow=${Math.pow(2.0, 10.0)} log10=${Math.log10(1000.0)}")
    println("hyp: ${Math.hypot(3.0, 4.0)}")
    println(stats(doubleArrayOf(2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0)))

    val joined = listOf("alpha", "beta").joinToString(separator = System.lineSeparator())
    println(joined.lines().size)
    print(String.format("%-8s|%8s|%n", "left", "right"))
    println(Math.toDegrees(Math.PI / 2))
    println(Math.round(2.5) to Math.round(-2.5))
    println(Int.MAX_VALUE + 1 == Int.MIN_VALUE)
    println("sqrt2=${Math.sqrt(2.0)}")
    println(Double.MAX_VALUE > 1e308)
    println(Double.NaN == Double.NaN)
    println(Double.NaN.isNaN())
    println(Math.cbrt(27.0) + Math.exp(0.0) + Math.log(1.0))
    println(Math.toRadians(180.0) == Math.PI)
    println(String.format("%e", 12345.678))
    println(String.format("%,d", 1234567))
}
