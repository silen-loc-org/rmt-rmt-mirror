class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun v(): Int = base + k
    }
    fun f(): List<In> = listOf(In(1), In(2))
}

fun main() {
    val o = Outer(7)
    for (i in o.f()) println(i.v())
}
