class Outer(val base: Int) {
    inner class In(val k: Int) {
        constructor() : this(9)
        fun value(): Int = k + base
    }
}

fun main() {
    val o = Outer(10)
    println(o.In(3).value())
}
