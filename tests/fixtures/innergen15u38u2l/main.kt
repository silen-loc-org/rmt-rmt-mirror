// Row 15u38u2l: a lambda passed to a function of an inner class of `Box<Int>`: its `it: T` is `int`, not `Object`.
class Box<T>(val v: T) {
    inner class Mapper {
        fun <R> twice(f: (T) -> R): List<R> = listOf(f(v), f(v))
    }
}

fun main() {
    println(Box(12).Mapper().twice { "n" })
}
