class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun value(): Int = k + base
    }
    fun make(): (Int) -> In = ::In
}

fun main() {
    val o = Outer(2)
    val g = o::In
    println(g(6).value())
    val h = Outer(10)::In
    println(h(1).value())
    println(o.make()(3).value())
}
