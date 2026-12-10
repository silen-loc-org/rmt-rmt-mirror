// Shapes with an abstract base, open members with super calls, an interface with a default method,
// a sealed when over the shapes, a companion counter, and a secondary constructor.
interface Named {
    val label: String
    fun banner(): String = "<$label>"
}

abstract class Shape(val sides: Int) : Named {
    companion object {
        var made = 0
            private set
        const val UNIT = 1.0
    }

    init {
        made++
    }

    abstract fun area(): Double

    open fun perimeter(): Double = 0.0

    override fun toString(): String = "$label[sides=$sides, area=${fmt(area())}]"
}

fun fmt(x: Double): String {
    val scaled = Math.round(x * 100)
    return "${scaled / 100}.${(scaled % 100).toString().padStart(2, '0')}"
}

open class Rect(val w: Double, val h: Double) : Shape(4) {
    override val label: String get() = "rect"
    override fun area(): Double = w * h
    override fun perimeter(): Double = 2 * (w + h)
}

class Square(side: Double) : Rect(side, side) {
    override val label: String get() = "square"
    override fun perimeter(): Double = super.perimeter()
    override fun banner(): String = "[" + super.banner() + "]"
}

class Tri(val a: Double, val b: Double, val c: Double) : Shape(3) {
    constructor(side: Double) : this(side, side, side)

    override val label: String get() = if (a == b && b == c) "equilateral" else "triangle"

    override fun area(): Double {
        val s = (a + b + c) / 2
        return Math.sqrt(s * (s - a) * (s - b) * (s - c))
    }

    override fun perimeter(): Double = a + b + c
}

class Dot : Shape(0) {
    override val label: String = "dot"
    override fun area(): Double = 0.0
}

sealed interface Report
data class Big(val name: String, val area: Double) : Report
data class Small(val name: String) : Report

fun classify(s: Shape): Report = when (s) {
    is Square -> Big("square", s.area())
    is Rect -> Big("rect", s.area())
    is Tri -> if (s.area() > 10) Big("tri", s.area()) else Small("tri")
    else -> Small(s.label)
}

fun main() {
    val shapes: List<Shape> = listOf(
        Rect(3.0, 4.5),
        Square(2.5),
        Tri(3.0, 4.0, 5.0),
        Tri(4.0),
        Dot(),
    )
    for (s in shapes) {
        println(s)
        println("  banner=${s.banner()} perimeter=${fmt(s.perimeter())}")
    }
    println("made=${Shape.made} unit=${Shape.UNIT}")
    for (s in shapes) println(classify(s))
    val total = shapes.sumOf { it.area() }
    println("total=${fmt(total)}")
    val biggest = shapes.maxByOrNull { it.area() }
    println(biggest?.label)
    val squares = shapes.filterIsInstance<Rect>().filter { it is Square }
    println(squares.map { it.label })
    println(shapes.groupBy { it.sides }.mapValues { it.value.size }.toSortedMap())
    val named: Named = Dot()
    println(named.banner())
    println(Tri(6.0).label + " " + Tri(3.0, 4.0, 5.0).label)
}
