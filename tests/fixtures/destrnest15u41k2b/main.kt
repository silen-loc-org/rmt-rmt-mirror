data class Parts(val a: String, val b: Int)

class Holder(val text: String) {
    fun viaAlso(d: String): String {
        val (x, y) = d.length.let { Parts(d, it) }.also { println(it) }
        return x + y
    }
}

fun shapeF(d: String): String {
    val (x, y) = d.length.let { it + 1 }.let { Parts(d, it) }
    return x + y
}

fun main() {
    println(Holder("abc").viaAlso("q"))
    println(shapeF("f"))
}
