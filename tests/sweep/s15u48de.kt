// Two inline lambdas passed to one inline function, one of them crossinline (row 15u48de).
inline fun <T, R> mapTwice(x: T, crossinline f: (T) -> R, g: (R) -> R): R = g(f(x))

fun main() {
    println(mapTwice("go", { it.uppercase() }, { it + "!" }))
    println(mapTwice(3, { it * 10 }, { it + 1 }))
    println(mapTwice(listOf(1, 2), { it.map { x -> x * 2 } }) { it.reversed() })
}
