inline fun <T> guard(f: () -> T): T {
    val r = f()
    return r
}

inline fun <T> showGuard(f: () -> T): T {
    val r = f()
    println(r)
    return r
}

class Box(val v: Int) {
    fun get(): Int = guard { v + 1 }
    fun getLong(): Long = guard { v.toLong() * 2L }
    fun flag(): Boolean = guard { v > 2 }
    fun shown(): Int = showGuard { v * 3 }
}

fun main() {
    println(Box(3).get())
    println(Box(3).getLong())
    println(Box(3).flag())
    println(Box(3).shown())
}
