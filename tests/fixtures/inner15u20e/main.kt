open class Base(val n: Int) {
    fun describe(): String = "base$n"
}

class Outer(val base: Int) {
    inner class In(val k: Int) : Base(3) {
        fun value(): Int = k + base + n
    }
}

fun main() {
    val o = Outer(10)
    println(o.In(4).value())
    println(o.In(1).describe())
}
