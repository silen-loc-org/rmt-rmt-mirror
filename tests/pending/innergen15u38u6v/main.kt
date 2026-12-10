// Row 15u38u6v: a vararg secondary constructor of an inner class of a generic class.
class Outer<U>(val base: U) {
    inner class In(val k: Int) {
        constructor(vararg s: String) : this(s.size)
        fun show(): String = "$k/$base"
    }

    fun count(): Int = In("a", "b").k
}

fun main() {
    println(Outer("s").count())
}
