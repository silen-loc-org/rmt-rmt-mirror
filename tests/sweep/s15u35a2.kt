class K(val base: Int) {
    fun f(): Int {
        val n by lazy { base * 2 }
        return n + 1
    }

    fun g(): String {
        val s by lazy { "text$base" }
        return s + "!"
    }

    fun h(): Int {
        val a by lazy { listOf(1, 2, 3) }
        var total = 0
        for (x in a) total += x
        return total
    }
}

fun main() {
    val k = K(5)
    println(k.f())
    println(k.g())
    println(k.h())
    println(K(7).f())
}
