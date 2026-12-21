class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }
}

fun Outer<String>.In.twice(): Int = get() * 2

fun main() {
    val o = Outer("a")
    println(o.In(3).twice())
}
