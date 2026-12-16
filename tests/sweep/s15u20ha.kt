class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun value(): Int = k + base
    }
}

fun main() {
    val o = Outer(2)
    val f: Outer.(Int) -> Outer.In = Outer::In
    println(o.f(4).value())
    println(Outer(10).f(1).value())
    val g: (Outer, Int) -> Outer.In = Outer::In
    println(g(Outer(5), 3).value())
    println(listOf(1, 2).map { Outer(7).f(it).value() })
}
