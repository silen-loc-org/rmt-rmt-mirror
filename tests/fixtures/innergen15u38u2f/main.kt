// Row 15u38u2f: the outer type arguments of an inner class instance (`Box("s").Mapper()`) are not substituted in its members.
class Box<T>(val v: T) {
    inner class Mapper {
        fun <R : Any> twice(f: (T) -> R): List<R> = listOf(f(v), f(v))
    }
}

fun main() {
    println(Box("s").Mapper().twice { it.length })
}
