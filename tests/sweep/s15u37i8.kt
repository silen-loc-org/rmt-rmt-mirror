// Class lambdas of inline functions: their `invoke` returns the wrapper of a primitive result, and is `void` for `Unit`.
inline fun kk(): () -> Int {
    val f: () -> Int = { 7 }
    return f
}
inline fun kb(): (Int) -> Boolean {
    val f: (Int) -> Boolean = { x -> x > 1 }
    return f
}
inline fun ku(): (Int) -> Unit {
    val f: (Int) -> Unit = { x -> println(x) }
    return f
}
fun main() {
    println(kk()())
    println(kb()(2))
    ku()(3)
}
