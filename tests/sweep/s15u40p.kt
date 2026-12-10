// An inline function's `T` given a `Double` and an `Int`: the lambda's `it` is unboxed from the erased argument.
inline fun <T, R> first(x: T, f: (T) -> R): R = f(x)

inline fun <T, R> twice(x: T, f: (T) -> R, g: (R) -> R): R = g(f(x))

fun main() {
    println(first(2.5) { it.toInt() })
    println(first(2) { it * 2 })
    println(twice(2.5, { it.toInt() }, { it * it }))
    println(twice(7L, { it.toString() }, { "$it;" }))
}
