// Unit conversion table: enum with lambdas in the constructor, a typealias for the converter, and Double formatting.
typealias Converter = (Double) -> Double

enum class Unit(val symbol: String, val toBase: Converter) {
    METER("m", { it }),
    FOOT("ft", { it * 0.3048 }),
    INCH("in", { it * 0.0254 }),
    MILE("mi", { it * 1609.344 }),
    KM("km", { it * 1000.0 });

    fun fromBase(v: Double): Double = v / toBase(1.0)
}

class Measure(val value: Double, val unit: Unit) {
    fun to(target: Unit): Measure = Measure(target.fromBase(unit.toBase(value)), target)

    operator fun plus(other: Measure): Measure = Measure(value + other.to(unit).value, unit)

    override fun toString(): String = "%.3f%s".format(value, unit.symbol)
}

fun parseMeasure(text: String): Measure? {
    val parts = text.trim().split(' ')
    if (parts.size != 2) return null
    val v = parts[0].toDoubleOrNull() ?: return null
    val u = Unit.entries.firstOrNull { it.symbol == parts[1] } ?: return null
    return Measure(v, u)
}

fun main() {
    val inputs = listOf("3 ft", "12 in", "2 km", "1 mi", "5 parsec", "x m", "7 m")
    val parsed = inputs.map { parseMeasure(it) }
    parsed.forEachIndexed { i, m -> println("${inputs[i]} -> $m") }

    val run = Measure(1.0, Unit.MILE)
    println(run.to(Unit.KM))
    println(run.to(Unit.FOOT))
    println(Measure(6.0, Unit.FOOT).to(Unit.INCH))
    println(Measure(100.0, Unit.METER).to(Unit.METER))

    val total = parsed.filterNotNull().fold(Measure(0.0, Unit.METER)) { acc, m -> acc + m }
    println("total=$total")

    val byBase = Unit.entries.associateWith { u -> u.toBase(1.0) }
    byBase.forEach { (u, f) -> println("${u.symbol}=%.4f".format(f)) }
    println(Unit.entries.map { it.name.length }.sum())
    println(Unit.valueOf("INCH").symbol)
    println(runCatching { Unit.valueOf("YARD") }.isFailure)
    val converter: Converter = Unit.FOOT.toBase
    println(converter(10.0))
    println(Unit.KM.fromBase(2500.0))
    val conversions = listOf(Unit.METER, Unit.KM).map { u -> Measure(1500.0, Unit.METER).to(u) }
    println(conversions)
    println(Measure(2.0, Unit.INCH).value * 2 == Measure(4.0, Unit.INCH).value)
    println(Unit.entries.maxByOrNull { it.toBase(1.0) }?.symbol)
    println(Unit.entries.sortedBy { it.toBase(1.0) }.map { it.symbol })
}
