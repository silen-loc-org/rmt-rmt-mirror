// Data classes: copy, componentN, equals/hashCode/toString, and collections of them.
data class Point(val x: Int, val y: Int, val label: String = "p")

data class Segment(val from: Point, val to: Point) {
    val length: Double get() = Math.hypot((to.x - from.x).toDouble(), (to.y - from.y).toDouble())
}

fun Point.shifted(dx: Int, dy: Int): Point = copy(x = x + dx, y = y + dy)

fun main() {
    val a = Point(1, 2)
    val b = a.copy(label = "b")
    val c = b.copy(x = 5)
    println(a)
    println(b)
    println(c)
    println(a == Point(1, 2, "p"))
    println(a == b)
    println(a.hashCode() == Point(1, 2).hashCode())
    val (x, y, label) = c
    println("destructured $x $y $label")
    val seg = Segment(a, c)
    println(seg)
    println(seg.length)
    val (f, t) = seg
    println(f.shifted(10, 10))
    println(t.shifted(-1, 0).label)

    val points = listOf(a, b, c, Point(0, 0), Point(1, 2, "q"))
    println(points.distinct().size)
    println(points.groupBy { it.x }.mapValues { (_, v) -> v.map { it.label } })
    println(points.associate { it.label to it.x * it.y })
    println(points.sortedBy { it.x * 10 + it.y })
    println(points.maxBy { it.x + it.y })
    println(points.count { it == a })
    val set = hashSetOf(a, Point(1, 2), b)
    println(set.size)
    var total = 0
    for ((px, py, _) in points) total += px * 3 - py
    println("total $total")
}
