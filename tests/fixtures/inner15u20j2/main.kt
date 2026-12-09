class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun v(): Int = base + k
    }
    val held: In = In(2)
    fun total(): Int = held.v()
}

fun main() {
    val o = Outer(5)
    println(o.total())
}
