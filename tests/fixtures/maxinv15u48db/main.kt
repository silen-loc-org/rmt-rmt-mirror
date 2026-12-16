fun main() {
    val ops = mapOf<String, (Int, Int) -> Int>("+" to { a, b -> a + b }, "max" to { a, b -> maxOf(a, b) })
    println(ops["max"]?.invoke(3, 9))
    println(ops.getValue("+")(2, 2))
}
