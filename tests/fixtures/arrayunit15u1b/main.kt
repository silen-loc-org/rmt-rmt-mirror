// `Array(n) { init }` whose init is `Unit` (a `println` body): the element is `kotlin/Unit`, and each element is the
// `Unit` object after the body's call (derived from kotlinc output: `anewarray kotlin/Unit`, `getstatic
// kotlin/Unit.INSTANCE` before `aastore`). The increment is marked again with the constructor's line, as `println`
// forgets its line. An `Array<Any?>` of a type parameter's value is `anewarray Object`.
fun unitInit(): Int {
    val a = Array(3) { println(it) }
    return a.size
}

fun unitVar(n: Int): Int {
    val a = Array(n) { println("i$it") }
    return a.size
}

fun <T> fill(n: Int, x: T) = Array<Any?>(n) { x }

fun main() {
    println(unitInit())
    println(unitVar(2))
    println(fill(2, "a").size)
}
