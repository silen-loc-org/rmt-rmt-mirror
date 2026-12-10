// Generics with bounds, interface default methods, and a sealed shape hierarchy.
interface Named {
    val name: String
    fun describe(): String = "named $name"
}

interface Scored : Named {
    fun score(): Int
    override fun describe(): String = "${super.describe()} score=${score()}"
}

sealed class Shape : Named {
    abstract fun area(): Double

    class Circle(val r: Double) : Shape() {
        override val name = "circle"
        override fun area(): Double = 3.0 * r * r
    }

    class Rect(val w: Double, val h: Double) : Shape() {
        override val name = "rect"
        override fun area(): Double = w * h
    }

    object Dot : Shape() {
        override val name = "dot"
        override fun area(): Double = 0.0
    }
}

data class Player(override val name: String, val points: Int) : Scored {
    override fun score(): Int = points * 2
}

fun <T : Comparable<T>> maxOf3(a: T, b: T, c: T): T {
    var best = a
    if (b > best) best = b
    if (c > best) best = c
    return best
}

fun <T> sumAreas(items: List<T>, area: (T) -> Double): Double {
    var total = 0.0
    for (item in items) total += area(item)
    return total
}

fun <T> describeAll(items: Iterable<T>): String where T : Named {
    return items.joinToString(separator = "; ") { it.describe() }
}

fun kindOf(s: Shape): String = when (s) {
    is Shape.Circle -> "round ${s.r}"
    is Shape.Rect -> if (s.w == s.h) "square ${s.w}" else "box ${s.w}x${s.h}"
    Shape.Dot -> "point"
}

fun main() {
    val shapes: List<Shape> = listOf(Shape.Circle(2.0), Shape.Rect(3.0, 3.0), Shape.Rect(2.0, 5.0), Shape.Dot)
    for (s in shapes) println("${s.name}: ${kindOf(s)} area=${s.area()}")
    println(sumAreas(shapes) { it.area() })
    println(describeAll(shapes))
    val players = listOf(Player("ann", 7), Player("bo", 3))
    println(describeAll(players))
    println(maxOf3(4, 9, 2))
    println(maxOf3("pear", "apple", "zebra"))
    println(maxOf3(1.5, -2.0, 0.5))
    val best = players.maxByOrNull { it.score() }
    println(best?.name ?: "none")
    val total = shapes.count { it is Shape.Rect }
    println("rects=$total")
}
