sealed class O<out T> {
    class S<out T>(val value: T) : O<T>()
    class F : O<Nothing>()
}

inline fun <T> O<T>.m(f: (T) -> Int): O<Int> = when (this) {
    is O.S -> {
        val r = f(value)
        O.S(r)
    }
    is O.F -> O.S(0)
}

inline fun <T> O<T>.n(f: (T) -> Int): Int = when (this) {
    is O.S -> f(value)
    is O.F -> 0
}

fun a(o: O<Int>): O<Int> = o.m { it + 1 }
fun b(o: O<Int>): O<Int> {
    return o.m { it + 2 }
}
fun c(o: O<Int>): Int = o.n { it + 1 }
fun main() {
    println(a(O.S(1)) is O.S<*>)
    println(c(O.S(4)))
}
