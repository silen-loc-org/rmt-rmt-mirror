fun f(xs: List<String>): List<Int> {
    val a = xs.map { it.length }
    val c = xs.map { it.length + 1 }
    val d = xs.map { it.length + 2 }
    return a
}

fun main() {
    println(f(listOf("a", "bb")))
}
