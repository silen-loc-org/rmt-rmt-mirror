class Counter(var count: Int)

fun main() {
    val c = Counter(1).apply { count = count + 1 }
    println(c.count)
    println("x".apply { })
}
