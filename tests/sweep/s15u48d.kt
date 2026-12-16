inline fun <T> measure(label: String, block: () -> T): T {
    val result = block()
    println("measured $label")
    return result
}

inline fun <T> guard(f: () -> T): T {
    val r = f()
    return r
}

class Box(val v: Int) {
    fun get(): Int = guard { 5 }
    fun plus(): Int = guard { v + 1 }
}

fun top(v: Int): Int = guard { v + 1 }

fun topLocal(v: Int): Int {
    val x = guard { v }
    return x
}

fun main() {
    val total = measure("sum") { (1..100).sum() }
    println(total)
    val constant = measure("const") { 5 }
    println(constant)
    println(Box(3).get())
    println(Box(3).plus())
    println(top(2))
    println(topLocal(4))
    val count = measure("count") { listOf(1, 2, 3).size }
    println(count)
}
