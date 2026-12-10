// Row 15u38u2: an inner class of a generic class with a generic function, and with a type parameter of its own.
class Box<T>(val v: T) {
    inner class Mapper {
        fun <R> map(f: (T) -> R): R = f(v)
        fun <R : Any> twice(f: (T) -> R): List<R> = listOf(f(v), f(v))
    }

    inner class Pair2<R>(val r: R) {
        fun both(): String = "$v/$r"
    }

    fun go(): String = Mapper().map { it.toString() } + Pair2("q").both()
}

fun main() {
    val b = Box(3)
    println(b.go())
    println(Box(12).Mapper().twice { "n" })
}
