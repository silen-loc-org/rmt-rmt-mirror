class K {
    fun f(): Int {
        val n by lazy { 42 }
        return n
    }

    fun g(): String {
        val s by lazy { "text" }
        return s + "!"
    }
}

fun main() {
    val k = K()
    println(k.f())
    println(k.g())
}
