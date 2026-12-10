// A function value that a generic call returns, erased to `Object`, invoked directly: kotlinc casts it to its
// `Function2` interface after `MapsKt.getValue`, then `invoke`s it with boxed arguments.
fun main() {
    val ops = mapOf<String, (Int, Int) -> Int>("+" to { a, b -> a + b }, "max" to { a, b -> maxOf(a, b) })
    println(ops.getValue("+")(2, 2))
    val f = ops.getValue("max")
    println(f(1, 5))
}
