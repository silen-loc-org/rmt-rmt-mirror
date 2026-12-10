// `is Full` without type arguments in a `when (this)` of a generic sealed class: `Full<R>` is inferred from `Box<R>`.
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
    println(Full("ab").map { it.length + 1 })
}
