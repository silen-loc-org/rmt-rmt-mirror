package p

fun interface Get {
    fun get(x: String): Int
}

inline fun composite(crossinline fn: (String) -> Int): Get = Get { _ -> fn("a") }

val lens = composite { it.length }

class Holder {
    fun apply(): Int = lens.get("b")
}

fun main() {
    println(Holder().apply())
}
