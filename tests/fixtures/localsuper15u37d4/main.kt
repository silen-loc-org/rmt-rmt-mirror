interface Shape {
    fun area(): Int
}

open class Base(val k: Int) {
    open fun base(): Int = k
}

fun main() {
    class Sq(val n: Int) : Shape {
        override fun area(): Int = n * n
    }
    class Sub(val n: Int) : Base(n) {
        fun twice(): Int = base() * 2
    }
    println(Sq(3).area())
    println(Sub(4).twice())
}
