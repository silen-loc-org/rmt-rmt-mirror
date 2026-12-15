// Sealed interface with data and object implementations, exhaustive `when`.
sealed interface Shape {
    val name: String
}

data class Circle(val radius: Double) : Shape {
    override val name = "circle"
}

data class Rect(val w: Double, val h: Double) : Shape {
    override val name = "rect"
}

data class Square(val side: Double) : Shape by Rect(side, side) {
    override val name = "square"
}

object Empty : Shape {
    override val name = "empty"
}

fun area(s: Shape): Double = when (s) {
    is Circle -> Math.PI * s.radius * s.radius
    is Rect -> s.w * s.h
    is Square -> s.side * s.side
    Empty -> 0.0
}

fun describe(s: Shape): String = when (s) {
    is Circle -> if (s.radius > 10) "big circle" else "circle"
    is Rect -> if (s.w == s.h) "square-ish rect" else "rect"
    is Square -> "square ${s.side}"
    Empty -> "nothing"
}

fun scale(s: Shape, k: Double): Shape = when (s) {
    is Circle -> s.copy(radius = s.radius * k)
    is Rect -> s.copy(w = s.w * k, h = s.h * k)
    else -> s
}

fun main() {
    val shapes: List<Shape> = listOf(Circle(1.0), Rect(2.0, 3.5), Empty, Circle(12.0), Rect(4.0, 4.0))
    for (s in shapes) {
        println("${s.name}: ${describe(s)} area=${"%.3f".format(area(s))}")
    }
    println(shapes.map { scale(it, 2.0).toString().substringBefore('@') })
    println(shapes.sumOf { area(it) }.toInt())
    val total = shapes.filterIsInstance<Rect>().fold(0.0) { acc, r -> acc + r.w + r.h }
    println("rect perimeter-ish $total")
    val sq = Square(3.0)
    println(area(sq))
    println(describe(sq))
    println(sq.side to sq.name)
    println(Empty.name.uppercase())
    val names = shapes.groupBy { it::class.simpleName ?: "?" }
    println(names.keys.sorted())
    println(shapes.indexOf(Empty))
}
