fun f(value: String, predicate: (String) -> Boolean): String {
    fun check(): Boolean = predicate(value)
    return g(value.takeIf(predicate), check())
}

fun g(a: String?, b: Boolean): String = (a ?: "") + b

fun main() {
    println(f("a") { it.isNotEmpty() })
}
