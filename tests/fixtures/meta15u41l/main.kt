// A nested data class of a generic sealed class, and a nested class of a generic class: their own type
// parameters come after the enclosing classes' in the metadata (`Check.Ok`'s `T` is `TP#1`).
sealed class Check<out T> {
    data class Ok<out T>(val value: T) : Check<T>()
    data class Fail(val reason: String) : Check<Nothing>()
}

class Outer<A, B> {
    class N<U>(val u: U) {
        fun get(): U = u
        fun <V> pair(v: V): Pair<U, V> = Pair(u, v)
    }
}

fun describe(c: Check<Int>): String = when (c) {
    is Check.Ok -> "ok ${c.value}"
    is Check.Fail -> "fail ${c.reason}"
}

fun main() {
    println(describe(Check.Ok(5)))
    println(describe(Check.Fail("x")))
    val n = Outer.N("s")
    println(n.get() + n.pair(2))
}
