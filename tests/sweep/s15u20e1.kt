// Sweep of row 15u20e1: an inner class that extends an inner class.
class Outer(val base: Int) {
    open inner class A(val x: Int) {
        fun value(): Int = x + base
    }
    inner class B : A(5) {
        fun total(): Int = value() * 2
    }
}

fun main() {
    val o = Outer(10)
    println(o.B().total())
    println(o.B().value())
}
