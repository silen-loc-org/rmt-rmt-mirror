// Row 15u23: an `Int` receiver of a generic extension (`a to b`) is boxed, so the `Pair` takes `Integer`s.
fun main() {
    val a = 2
    val p = a to a * a
    println(p)
    println(a.to(3))
    println(listOf(1, 2, 3).associate { it to it * it }[3])
    val b = 5
    println(b.to("x"))
}
