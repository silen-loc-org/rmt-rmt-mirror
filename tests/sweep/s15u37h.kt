// A function value that a generic `Map` call returns, invoked directly with arguments.
fun main() {
    val ops = mapOf<String, (Int, Int) -> Int>("+" to { a, b -> a + b }, "max" to { a, b -> maxOf(a, b) })
    println(ops.getValue("+")(2, 2))
    val f = ops.getValue("max")
    println(f(1, 5))
}
