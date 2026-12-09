fun join(xs: List<String>): String = xs.fold("") { acc, s -> acc + s }

fun pick(xs: List<String>, extra: String): List<String> = xs.fold(listOf()) { list, s -> list + (s + extra) }

fun main() {
    println(join(listOf("a", "b")))
    println(pick(listOf("c"), "!"))
}
