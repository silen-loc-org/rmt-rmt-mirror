data class Point(val x: Int, val label: String)

fun main() {
    println(Point(1, "a").x)
    println(Point(1, "a").label)
    println(Point(1, "a").component1())
    println(Point(1, "a").component2())
    println(Point(1, "a").toString())
    println(Point(1, "a").hashCode())
}
