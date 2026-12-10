// Row 15u38u5: an inner class with type parameters of its own in a generic class, reading both.
class Outer<U>(val base: U) {
    inner class Wrap<V>(val v: V) {
        fun show(): String = "$v/$base"
    }

    fun wrap(): String = Wrap("q").show()
}

fun main() {
    println(Outer("s").wrap())
    println(Outer(4).Wrap(2.5).show())
}
