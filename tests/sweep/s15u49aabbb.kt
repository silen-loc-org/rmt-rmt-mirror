fun fail(m: String): Nothing = throw IllegalStateException(m)

fun pick(list: List<Any?>, i: Int): Any = list[i] ?: fail("null at $i")

fun main() {
    val list: List<Any?> = listOf(null, 1, "x", null, 'c', 5)
    val x: Any = list[4] ?: fail("no char")
    println(x == 'c')
    println(x == 'd')
    val y: Any = pick(list, 5)
    val eqInt: Boolean = y == 5
    println(eqInt)
    println(y == 5L)
    val z: Any = list[2] ?: "x"
    println(z == "x")
    println(z == 1)
    val w: Any = pick(list, 1)
    println(w == 1)
    println(w != 1)
}
