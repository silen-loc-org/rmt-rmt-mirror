// Row 15u38u4: an inner class of an inner class of a generic class.
class Outer<U>(val base: U) {
    inner class Mid {
        inner class Leaf(val k: Int) {
            fun show(): String = "$k"
        }
    }

    fun leaf(): Int = Mid().Leaf(2).k
}

fun main() {
    println(Outer("s").leaf())
}
