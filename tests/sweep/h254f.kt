sealed interface Shape {
    sealed interface Polygon : Shape {
        data class Rect(val w: Int, val h: Int) : Polygon
        data class Tri(val a: Int, val b: Int, val c: Int) : Polygon
        data class Reg(val n: Int, val side: Int) : Polygon
    }

    sealed class Curve : Shape {
        data class Circle(val r: Int) : Curve()

        sealed class Arc : Curve() {
            data class Quarter(val r: Int) : Arc()
            data class Span(val r: Int, val deg: Int) : Arc()
        }
    }

    data object Point : Shape
}

fun area(s: Shape): Int = when (s) {
    is Shape.Polygon.Rect -> s.w * s.h
    is Shape.Polygon.Tri -> (s.a + s.b + s.c) * 2
    is Shape.Polygon.Reg -> s.n * s.side * s.side
    is Shape.Curve.Circle -> 3 * s.r * s.r
    is Shape.Curve.Arc.Quarter -> 3 * s.r * s.r / 4
    is Shape.Curve.Arc.Span -> 3 * s.r * s.r * s.deg / 360
    Shape.Point -> 0
}

fun describe(s: Shape): String = when (s) {
    is Shape.Polygon -> when (s) {
        is Shape.Polygon.Rect -> if (s.w == s.h) "square${s.w}" else "rect"
        is Shape.Polygon.Tri -> if (s.a == s.b && s.b == s.c) "equilateral" else "tri"
        is Shape.Polygon.Reg -> "reg${s.n}"
    }
    is Shape.Curve -> when (s) {
        is Shape.Curve.Circle -> "circle"
        is Shape.Curve.Arc -> "arc:" + when (s) {
            is Shape.Curve.Arc.Quarter -> "q"
            is Shape.Curve.Arc.Span -> "s${s.deg}"
        }
    }
    Shape.Point -> "point"
}

fun weight(s: Shape): Int {
    var w = 0
    if (s is Shape.Polygon.Reg && s.n > 4) w += 10
    if (s is Shape.Curve.Arc.Span) w += s.deg / 90
    when {
        s is Shape.Curve.Circle && s.r > 2 -> w += 5
        s is Shape.Polygon && s !is Shape.Polygon.Tri -> w += 2
        s == Shape.Point -> w = -1
    }
    return w
}

fun fromCode(code: String): Shape? {
    val parts = code.split(':')
    return when (parts[0]) {
        "R" -> Shape.Polygon.Rect(parts[1].toInt(), parts[2].toInt())
        "T" -> Shape.Polygon.Tri(parts[1].toInt(), parts[2].toInt(), parts[3].toInt())
        "N" -> Shape.Polygon.Reg(parts[1].toInt(), parts[2].toInt())
        "C" -> Shape.Curve.Circle(parts[1].toInt())
        "Q" -> Shape.Curve.Arc.Quarter(parts[1].toInt())
        "S" -> Shape.Curve.Arc.Span(parts[1].toInt(), parts[2].toInt())
        "P" -> Shape.Point
        else -> null
    }
}

fun summarize(shapes: List<Shape>): Map<String, Int> {
    val counts = LinkedHashMap<String, Int>()
    for (s in shapes) {
        val key = when (s) {
            is Shape.Polygon -> "polygon"
            is Shape.Curve.Arc -> "arc"
            is Shape.Curve -> "curve"
            Shape.Point -> "point"
        }
        counts[key] = (counts[key] ?: 0) + 1
    }
    return counts
}

fun main() {
    val codes = listOf("R:3:3", "R:2:5", "T:3:3:3", "T:2:3:4", "N:6:2", "C:2", "C:5", "Q:4", "S:6:180", "P", "X:1")
    val shapes = codes.mapNotNull { fromCode(it) }
    println("parsed ${shapes.size} of ${codes.size}")
    for (s in shapes) {
        println("${describe(s).padEnd(14)} area=${area(s).toString().padStart(4)} w=${weight(s)}")
    }
    println(summarize(shapes))

    val byArea = shapes.sortedWith(compareByDescending<Shape> { area(it) }.thenBy { describe(it) })
    println(byArea.map { describe(it) })

    val polygons = shapes.filterIsInstance<Shape.Polygon>()
    println("polygons=${polygons.size} total=${polygons.sumOf { area(it) }}")

    val totals = shapes.groupBy { it::class.simpleName ?: "?" }.mapValues { (_, v) -> v.size }
    println(totals.toSortedMap())

    println(Shape.Polygon.Rect(2, 2) == Shape.Polygon.Rect(2, 2))
    println(Shape.Curve.Arc.Span(1, 2).copy(deg = 9))
    println(Shape.Point.hashCode() == Shape.Point.hashCode())
    println(weight(Shape.Point))
}
