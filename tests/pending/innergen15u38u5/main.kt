// Row 15u38u5: an inner class with type parameters of its own, in a generic class.
class Outer<U>(val base: U) {
    inner class Wrap<V>(val v: V) {
        fun show(): String = "$v"
    }

    fun wrap(): Int = Wrap(3).v
}

fun main() {
    println(Outer("s").wrap())
}
