// Safe calls of function values that return a primitive: the `Int?` result stays boxed.
fun main() {
    val ops = mapOf<String, (Int, Int) -> Int>("+" to { a, b -> a + b }, "max" to { a, b -> maxOf(a, b) })
    println(ops["max"]?.invoke(3, 9))
    println(ops["none"]?.invoke(3, 9))
    println(ops.getValue("+")(2, 2))
    val flags: Map<String, (Long) -> Boolean> = mapOf("even" to { x: Long -> x % 2L == 0L })
    println(flags["even"]?.invoke(4L))
    println(flags["odd"]?.invoke(4L))
    val sizes: Map<String, () -> Double> = mapOf("pi" to { 3.5 })
    println(sizes["pi"]?.invoke())
    val s = ops["max"]?.invoke(10, 2) ?: -1
    println(s)
}
