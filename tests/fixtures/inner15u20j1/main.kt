class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun v(): Int = base + k
    }
    fun take(x: In): Int = x.v() + base
}

fun main() {
    val o = Outer(3)
    println(o.take(o.In(4)))
}
