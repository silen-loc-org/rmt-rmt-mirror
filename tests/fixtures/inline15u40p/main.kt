// An inline function's `T` given a `Double`: the lambda's `it` is the unboxed `Double` (`checkcast Number;
// doubleValue`). rmt's output is right, its slots are not kotlinc's (row 15u40p).
inline fun <T, R> first(x: T, f: (T) -> R): R = f(x)

fun main() {
    println(first(2.5) { it.toInt() })
    println(first(2) { it * 2 })
}
