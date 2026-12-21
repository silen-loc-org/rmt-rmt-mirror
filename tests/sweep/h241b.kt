import kotlin.math.PI
import kotlin.math.sqrt

sealed class Shape {
    abstract val name: String
}

data class Circle(val radius: Double) : Shape() {
    override val name: String get() = "circle"
}

data class Rect(val w: Double, val h: Double) : Shape() {
    override val name: String get() = "rect"
}

data class Triangle(val a: Double, val b: Double, val c: Double) : Shape() {
    override val name: String get() = "triangle"
}

object Unit2 {
    const val SCALE = 2
}

fun area(s: Shape): Double = when (s) {
    is Circle -> PI * s.radius * s.radius
    is Rect -> s.w * s.h
    is Triangle -> {
        val p = (s.a + s.b + s.c) / 2
        sqrt(p * (p - s.a) * (p - s.b) * (p - s.c))
    }
}

fun perimeter(s: Shape): Double {
    return when (s) {
        is Circle -> 2 * PI * s.radius
        is Rect -> 2 * (s.w + s.h)
        is Triangle -> s.a + s.b + s.c
    }
}

fun describe(s: Shape): String = when (s) {
    is Circle -> if (s.radius > 10) "big circle" else "small circle"
    is Rect -> if (s.w == s.h) "square" else "rectangle"
    else -> "other ${s.name}"
}

fun scaleAll(shapes: List<Shape>, factor: Int): List<Shape> =
    shapes.map { s ->
        when (s) {
            is Circle -> s.copy(radius = s.radius * factor)
            is Rect -> s.copy(w = s.w * factor, h = s.h * factor)
            is Triangle -> s.copy(a = s.a * factor, b = s.b * factor, c = s.c * factor)
        }
    }

fun main() {
    val shapes: List<Shape> = listOf(
        Circle(1.0),
        Rect(2.0, 3.0),
        Triangle(3.0, 4.0, 5.0),
        Rect(4.0, 4.0),
        Circle(12.0)
    )
    for (s in shapes.sortedBy { area(it) }) {
        println("${s.name}: area=${"%.2f".format(area(s))} perim=${"%.2f".format(perimeter(s))} ${describe(s)}")
    }
    val total = shapes.sumOf { area(it) }
    println("total=%.3f".format(total))
    val doubled = scaleAll(shapes, Unit2.SCALE)
    println("doubled total=%.3f".format(doubled.sumOf { area(it) }))
    val (first, second) = shapes.take(2)
    println("first=$first second=$second")
    println(first == Circle(1.0))
    println(shapes.filterIsInstance<Rect>().map { it.w + it.h })
    val byName = shapes.groupBy { it.name }
    for ((k, v) in byName) println("$k -> ${v.size}")
    println(shapes.count { describe(it).startsWith("big") })
}
