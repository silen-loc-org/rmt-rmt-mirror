fun e(): List<String> = listOf()

fun m(): Map<String, Int> = mapOf()

fun f(xs: List<String>): List<String> = xs.fold(listOf()) { list, s -> list + s }

fun main() {
    println(e())
    println(m())
    println(f(listOf("x")))
}
