// An inner class that extends an inner class: the superclass constructor call takes the outer instance
// (`aload_0; aload_1; iconst_5; invokespecial Outer$A.<init>(LOuter;I)V`), and the supertype's metadata
// names the outer class (derived from kotlinc output).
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
