open class Outer<T>(val t: T) {
    open inner class In(val n: Int) {
        fun tag(): T = t
        open fun twice(): Int = n * 2
    }
}

class Base : Outer<String>("s") {
    inner class Sub : In(7)
}

fun main() {
    val b = Base()
    val s = b.Sub()
    println(s.n)
    println(s.twice())
    println(s.tag())
    println(b.t)
}
