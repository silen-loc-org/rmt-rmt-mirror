class Outer(val base: Int) {
    inner class In(val k: Int) {
        inner class Deeper(val m: Int) {
            fun value(): Int = m + k + base
        }
    }
}

fun main() {
    val o = Outer(10)
    val d = o.In(3).Deeper(4)
    println(d.value())
}
