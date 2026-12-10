// Geometry service: a sealed Shape hierarchy with data classes, when expressions with smart casts over
// several sealed levels, a Result-like sealed Outcome (not kotlin.Result), and a fold over shapes.
sealed class Shape {
    data class Circle(val r: Double) : Shape()
    data class Rect(val w: Double, val h: Double) : Shape()
    data class Poly(val pts: List<Pair<Int, Int>>) : Shape()
    object Empty : Shape()
}

sealed class Check<out T> {
    data class Ok<out T>(val value: T) : Check<T>()
    data class Fail(val reason: String) : Check<Nothing>()
}

fun <T, R> Check<T>.map(f: (T) -> R): Check<R> = when (this) {
    is Check.Ok -> Check.Ok(f(value))
    is Check.Fail -> Check.Fail(reason)
}

fun <T> Check<T>.orElse(fallback: T): T = if (this is Check.Ok) value else fallback

fun validate(s: Shape): Check<Shape> = when (s) {
    is Shape.Circle -> if (s.r > 0) Check.Ok(s) else Check.Fail("radius ${s.r}")
    is Shape.Rect -> if (s.w > 0 && s.h > 0) Check.Ok(s) else Check.Fail("side")
    is Shape.Poly -> if (s.pts.size >= 3) Check.Ok(s) else Check.Fail("only ${s.pts.size} points")
    Shape.Empty -> Check.Fail("empty")
}

fun area2(s: Shape): Double = when (s) {
    is Shape.Circle -> 3.0 * s.r * s.r
    is Shape.Rect -> s.w * s.h
    is Shape.Poly -> shoelace(s.pts)
    Shape.Empty -> 0.0
}

fun shoelace(pts: List<Pair<Int, Int>>): Double {
    var twice = 0L
    for (i in pts.indices) {
        val (x1, y1) = pts[i]
        val (x2, y2) = pts[(i + 1) % pts.size]
        twice += x1.toLong() * y2 - x2.toLong() * y1
    }
    return kotlin.math.abs(twice) / 2.0
}

fun describe(s: Shape): String = when (s) {
    is Shape.Circle, is Shape.Rect -> "smooth-or-box ${s::class.simpleName}"
    is Shape.Poly -> "poly with ${s.pts.size}"
    Shape.Empty -> "nothing"
}

fun main() {
    val shapes = listOf(
        Shape.Circle(2.0),
        Shape.Rect(3.0, 4.0),
        Shape.Poly(listOf(0 to 0, 4 to 0, 4 to 3)),
        Shape.Poly(listOf(0 to 0, 1 to 1)),
        Shape.Rect(-1.0, 2.0),
        Shape.Empty,
        Shape.Circle(0.0),
    )
    for (s in shapes) {
        val v = validate(s)
        val line = when (v) {
            is Check.Ok -> "ok area=${area2(v.value)}"
            is Check.Fail -> "fail: ${v.reason}"
        }
        println("${describe(s)} -> $line")
    }
    val areas = shapes.map { validate(it).map { ok -> area2(ok) }.orElse(-1.0) }
    println(areas)
    println(areas.sum())
    val total = shapes.fold(0) { acc, s -> if (validate(s) is Check.Ok) acc + 1 else acc }
    println("valid=$total")
    println(Check.Ok(5).map { it * 2 }.orElse(0))
    println(Check.Fail("x").map { it.toString() }.orElse("default"))
    println(Shape.Poly(listOf(1 to 2)) == Shape.Poly(listOf(1 to 2)))
    println(Shape.Circle(1.5).copy(r = 2.5))
}
