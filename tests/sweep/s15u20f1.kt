// Sweep of row 15u20f1: a secondary constructor of an inner class with default arguments.
class Outer(val base: Int) {
    inner class In(val k: Int) {
        constructor(a: String = "abc") : this(a.length * 7)
        fun value(): Int = k + base
    }
}

fun main() {
    val o = Outer(10)
    println(o.In(3).value())
    println(o.In().value())
    println(o.In("xy").value())
}
