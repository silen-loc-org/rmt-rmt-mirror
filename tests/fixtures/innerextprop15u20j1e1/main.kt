class Outer<U>(val u: U) {
    inner class In(val n: Int) {
        fun get(): Int = n + 1
    }
}

val Outer<String>.In.doubled: Int get() = n * 2

class Host {
    val Outer<String>.In.tripled: Int get() = n * 3
    fun run(o: Outer<String>): Int = o.In(4).tripled
}

fun main() {
    val o = Outer("a")
    println(o.In(3).doubled)
    println(Host().run(o))
}
