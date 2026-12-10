// Row 15u38u6: a secondary constructor of an inner class of a generic class.
class Outer<U>(val base: U) {
    inner class In(val k: Int) {
        constructor(s: String) : this(s.length)
        fun show(): String = "$k"
    }

    fun count(): Int = In("abc").k
}

fun main() {
    println(Outer("s").count())
}
