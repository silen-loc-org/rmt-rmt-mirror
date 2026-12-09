class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun value(): Int = k + base
    }

    fun take(x: In): Int = x.value()

    val held: In = In(7)

    fun all(): List<In> = listOf(In(1), In(2))
}

fun main() {
    val o = Outer(10)
    println(o.take(o.held))
    println(o.all().map { it.value() })
}
