open class Spec(val get: (String) -> List<String>, val n: Int)

object Field : Spec({ name -> listOf(name).filter { it.isNotEmpty() } }, listOf(1).map { it + 1 }.size)

class C(val x: List<String>) {
    val y: Int
    init {
        y = x.map { it.length }.size
    }
    fun f() = x.map { it + "a" }
}

fun use2(g: (String) -> List<String>) = g("a").size

fun h1() = use2 { name -> listOf(name).filter { it.isNotEmpty() } }
fun h2() = listOf(1).map { it + 1 }.size

class K(val n: Int) {
    constructor() : this(listOf(1).map { it + 1 }.size)
}

fun main() {
    println(Field.n + C(listOf("a")).y + h1() + h2() + K().n)
}
