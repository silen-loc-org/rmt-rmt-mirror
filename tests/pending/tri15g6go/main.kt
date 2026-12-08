fun f(x: Any): Int = when (x) {
    is String -> (x as String?) ?: error("c")
    else -> ""
}.length

fun main() {
    println(f("a"))
}
