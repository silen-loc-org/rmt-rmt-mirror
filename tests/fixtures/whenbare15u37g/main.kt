// `is Full` without type arguments in a `when (this)` of a generic sealed class: kotlinc infers `Full<R>` from the
// subject's `Box<R>`, so `value` is the `R` of `map`'s function parameter.
sealed class Box<R> {
    fun <T> map(f: (R) -> T): T? = when (this) {
        is Full -> f(value)
        is Empty -> null
    }
}

class Full<R>(val value: R) : Box<R>()

class Empty<R> : Box<R>()

fun main() {
    println(Full(3).map { it * 2 })
    println(Empty<Int>().map { it * 2 })
}
