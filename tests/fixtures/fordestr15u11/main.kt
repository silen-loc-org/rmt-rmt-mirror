data class Pt(val x: Int, val y: String)

fun entries(map: Map<Int, String>) {
    for ((k, v) in map) println("$k=$v")
}

fun indexed(list: List<String>) {
    for ((i, x) in list.withIndex()) println("$i $x")
}

fun pairs() {
    for ((a, b) in listOf(1 to 2)) println(a + b)
}

fun points(list: List<Pt>) {
    for ((x, y) in list) println("$x $y")
}

fun main() {
    entries(mapOf(1 to "a", 2 to "b"))
    indexed(listOf("a", "b"))
    pairs()
    points(listOf(Pt(1, "p")))
}
