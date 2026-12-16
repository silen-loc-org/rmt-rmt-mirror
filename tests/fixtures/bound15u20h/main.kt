class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun value(): Int = k + base
    }
}

fun main() {
    val o = Outer(2)
    val g = o::In
    println(g(6).value())
}
