// Row 15u38u2: an inner class of a generic class whose supertype or member reads the outer type parameter (b13 `Ring`).
class Box<T>(val v: T) {
    inner class Peek {
        fun get(): T = v
    }

    fun peek(): T = Peek().get()
}

fun main() {
    println(Box("x").peek())
}
